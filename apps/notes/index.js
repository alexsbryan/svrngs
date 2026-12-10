// SPDX-License-Identifier: AGPL-3.0-or-later
import { AWAY, ask, listSays } from './answer.js';

const $ = (id) => document.getElementById(id);
const NOT_SAVED = `Your edit may not have been saved. ${AWAY} Keep your text, then press Save again.`;

/** @type {{ path: string, version: string } | null} */
let open = null;
let edited = false;
let saving = false;

const noteIn = (hash) => new URLSearchParams(hash.slice(1)).get('note');
const nameOf = (path) => path.split('/').at(-1).replace(/\.md$/, '');

function row(note) {
  const li = document.createElement('li');
  const link = document.createElement('a');
  link.href = `#${new URLSearchParams({ note: note.path })}`;
  link.textContent = nameOf(note.path);
  li.append(link);
  const folder = note.path.split('/').slice(0, -1).join('/');
  if (folder) li.append(` in ${folder}`);
  return li;
}

async function showList() {
  open = null;
  $('editor').hidden = true;
  $('list').hidden = false;
  $('listing').textContent = 'Opening your notes…';
  const answer = await ask('api/notes');
  // A computer that can't be reached keeps the last list it gave, never an empty one.
  if (answer.body) $('notes').replaceChildren(...answer.body.notes.map(row));
  $('listing').textContent = listSays(answer);
}

async function showNote(path) {
  open = null;
  $('list').hidden = true;
  $('editor').hidden = false;
  $('title').textContent = nameOf(path);
  $('text-label').textContent = `Text of ${nameOf(path)}`;
  $('note').hidden = true;
  $('saving').textContent = '';
  $('opening').textContent = 'Opening…';
  const answer = await ask(`api/note?${new URLSearchParams({ path })}`);
  if (!answer.body) {
    $('opening').textContent = answer.words;
    return;
  }
  open = { path, version: answer.body.version };
  edited = false;
  $('text').value = answer.body.text;
  $('opening').textContent = '';
  $('note').hidden = false;
  $('title').focus();
}

function route() {
  const path = noteIn(location.hash);
  if (path === open?.path) return;
  if (edited && !confirm('Leave this note without saving your edit?')) {
    location.hash = new URLSearchParams({ note: open.path }).toString();
    return;
  }
  edited = false;
  void (path ? showNote(path) : showList());
}

$('text').addEventListener('input', () => {
  edited = true;
  $('saving').textContent = '';
});

$('note').addEventListener('submit', async (event) => {
  event.preventDefault();
  if (saving || !open) return;
  saving = true;
  $('saving').textContent = 'Saving…';
  const sent = { ...open, text: $('text').value };
  const answer = await ask('api/note', {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-notes-save': '1' },
    body: JSON.stringify(sent),
  });
  saving = false;
  if (!answer.body) {
    $('saving').textContent = answer.words === AWAY ? NOT_SAVED : answer.words;
    return;
  }
  open.version = answer.body.version;
  edited = $('text').value !== sent.text;
  $('saving').textContent = 'Saved on the computer with these notes.';
});

addEventListener('hashchange', route);
addEventListener('beforeunload', (event) => {
  if (edited) event.preventDefault();
});
$('title').tabIndex = -1;
route();

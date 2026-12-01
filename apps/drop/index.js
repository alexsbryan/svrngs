// SPDX-License-Identifier: AGPL-3.0-or-later
const $ = (id) => document.getElementById(id);
const api = 'api/posts';
const size = (bytes) =>
  bytes < 1024
    ? `${bytes} B`
    : bytes < 1024 ** 2
      ? `${(bytes / 1024).toFixed(1)} KiB`
      : `${+(bytes / 1024 ** 2).toFixed(1)} MiB`;

let limits;
let sending = false;
let reading = false;
let seen;

function row(post) {
  const li = document.createElement('li');
  const by = document.createElement('strong');
  by.textContent = post.author;
  const time = document.createElement('time');
  time.dateTime = new Date(post.at).toISOString();
  time.textContent = new Date(post.at).toLocaleString();
  li.append(by, ' ', time);
  if (post.note) {
    const p = document.createElement('p');
    p.textContent = post.note;
    li.append(p);
  }
  if (post.file) {
    const link = document.createElement('a');
    link.href = `api/files/${encodeURIComponent(post.id)}`;
    // Let the response name the download: a download attribute can bypass
    // the worker that carries this app's requests to the lender.
    link.textContent = `Download ${post.file.name} (${size(post.file.size)})`;
    li.append(link);
  }
  return li;
}

async function refresh() {
  if (reading) return;
  reading = true;
  try {
    const res = await fetch(api);
    if (!res.ok) throw new Error(`Drop answered ${res.status}.`);
    const board = await res.json();
    if (board.preview)
      $('intro').textContent = 'Preview on this computer. Try posting a note or file.';
    limits = board.limits;
    $('note').maxLength = limits.note;
    $('limit').textContent = `(up to ${size(limits.file)})`;
    const snapshot = board.posts.map((post) => post.id).join(' ');
    if (snapshot !== seen) $('posts').replaceChildren(...board.posts.map(row));
    seen = snapshot;
    $('status').textContent = board.posts.length ? '' : 'Nothing posted yet.';
  } catch (error) {
    console.debug('drop: the board could not be read', error);
    $('status').textContent = seen
      ? 'Drop isn’t answering. These are the last posts we saw.'
      : 'Drop isn’t answering. We’ll try again.';
  } finally {
    reading = false;
    $('send').disabled = sending || !limits;
  }
}

$('post').addEventListener('submit', async (event) => {
  event.preventDefault();
  if (sending || !limits) return;
  const note = $('note').value.trim();
  const file = $('file').files[0];
  if (!note && !file) {
    $('posting').textContent = 'Write a note or choose a file first.';
    return;
  }
  if (file && file.size > limits.file) {
    $('posting').textContent = `Choose a file up to ${size(limits.file)}.`;
    return;
  }
  const body = new FormData();
  if (note) body.set('note', note);
  if (file) body.set('file', file);
  sending = true;
  $('send').disabled = $('note').disabled = $('file').disabled = true;
  $('posting').textContent = file ? 'Uploading…' : 'Posting…';
  try {
    const res = await fetch(api, { method: 'POST', headers: { 'x-drop-post': '1' }, body });
    if (!res.ok) {
      const answer = await res.json().catch(() => null);
      $('posting').textContent =
        answer?.words ?? 'Drop couldn’t confirm the post. Check the board before trying again.';
      return;
    }
    $('post').reset();
    $('posting').textContent = 'Posted.';
    await refresh();
  } catch (error) {
    console.debug('drop: the post was not confirmed', error);
    $('posting').textContent =
      'Drop couldn’t confirm the post. Check the board before trying again.';
  } finally {
    sending = false;
    $('send').disabled = $('note').disabled = $('file').disabled = false;
  }
});

void refresh();
setInterval(() => {
  if (!document.hidden) void refresh();
}, 4000);
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) void refresh();
});

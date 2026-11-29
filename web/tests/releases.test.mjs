// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

// RELEASES.md carries a release's pictures (crates/svrngs/tests/scenes/
// borrow-pictures.sh makes the borrow ones) by a path in this repository:
// GitHub draws it in the file, and scripts/release.sh names it at the
// release's tag in the notes. A picture shows only if its file is here and
// is the image it says, and reaches a screen reader only by its words.
const ROOT = new URL('../../', import.meta.url);
const MAGIC = { gif: 'GIF8', png: '\x89PNG' };

test('every picture RELEASES.md shows is a file here, with words for it', () => {
  const notes = readFileSync(new URL('RELEASES.md', ROOT), 'utf8');
  const pictures = [...notes.matchAll(/!\[([^\]]*)\]\(([^)\s]+)\)/g)];
  for (const [, words, path] of pictures) {
    assert.ok(words.trim().length > 0, `${path} has no words for a screen reader`);
    assert.match(path, /^docs\/pictures\//, `${path} is not under docs/pictures/`);
    const kind = path.split('.').pop();
    assert.ok(kind in MAGIC, `${path} is not a .gif or .png`);
    let head;
    try {
      head = readFileSync(new URL(path, ROOT)).subarray(0, 4).toString('latin1');
    } catch (e) {
      assert.fail(`${path}, named in RELEASES.md, is not in the repository: ${e.code}`);
    }
    assert.equal(head, MAGIC[kind], `${path} is not a ${kind}`);
  }
});

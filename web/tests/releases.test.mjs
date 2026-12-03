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

// Every feature a release tells of is shown, not only told (operator,
// 2026-12-03: V1.17.0 and V1.17.1 shipped with none). A feature is a
// paragraph that opens in bold; a picture of it follows before the next
// feature or section. Sections before V1.17.0 are history and not held.
const SHOWN_FROM = [1, 17, 0];

test('every feature from V1.17.0 on is followed by a picture', () => {
  const notes = readFileSync(new URL('RELEASES.md', ROOT), 'utf8');
  for (const section of notes.split(/^(?=## V)/m).slice(1)) {
    // Older releases name no patch, or no minor: V1.11 is V1.11.0.
    const version = section.match(/^## (V(\d+)(?:\.(\d+))?(?:\.(\d+))?)/);
    assert.ok(version, `a section heading names no version: ${section.split('\n')[0]}`);
    const [major, minor, patch] = version.slice(2).map((n) => Number(n ?? 0));
    const order = major - SHOWN_FROM[0] || minor - SHOWN_FROM[1] || patch - SHOWN_FROM[2];
    if (order < 0) continue;
    const unshown = [];
    let feature = null;
    for (const paragraph of section.split(/\n\s*\n/).map((p) => p.trim())) {
      if (paragraph.startsWith('**')) {
        if (feature) unshown.push(feature);
        feature = paragraph.match(/^\*\*([^*]+)\*\*/)?.[1] ?? paragraph.slice(0, 40);
      } else if (/^!\[[^\]]*\]\([^)\s]+\)/.test(paragraph)) {
        feature = null;
      }
    }
    if (feature) unshown.push(feature);
    assert.deepEqual(unshown, [], `${version[1]} tells of features no picture shows`);
  }
});

// model.mjs — the three pictures of docs/MODEL.md, as data in the kit's look
// and its one legend: the five nouns and two kinds of thing, the layers, and
// the links. Each says what its section of MODEL.md says, in that page's
// words. build.mjs calls model(k, draw).

export function model(k, draw) {
  const { C } = k;
  const T = (x, y, str, o) => k.text(x, y, str, o);
  // A name in a box of its layer's color.
  const chip = (x, y, str, fill, { dash = null, size = 15 } = {}) => {
    const w = Math.round(k.width(str, size)) + 24;
    return {
      s: k.rect(x, y, w, 34, { fill, sw: 2, dash }) + T(x + 12, y + 23, str, { size }),
      w,
    };
  };
  const chips = (x, y, names, fill) => {
    let s = '';
    for (const name of names) {
      const c = chip(x, y, name, fill);
      s += c.s;
      x += c.w + 8;
    }
    return s;
  };

  // ==========================================================================
  // 1 — five nouns, two kinds of thing
  // ==========================================================================
  {
    const W = 1200,
      H = 790;
    let b = k.band(
      W,
      'Five nouns, two kinds of thing.',
      'You, a group, a computer, a thing, a link.',
      1,
      3,
    );

    b += k.heading(40, 180, 560, 1, 'A group, its computers, their things');
    b += k.owned(40, 206, 560, 400, 'House');
    b += k.circle(140, 258, 17, { fill: C.people });
    b += T(140, 262, 'you', { size: 12, weight: 700, anchor: 'middle' });
    [
      [70, 'Ana’s computer', true, true],
      [240, 'Ben’s computer', false, true],
      [410, 'Cy’s computer, off', false, false],
    ].forEach(([x, name, lends, on]) => {
      const dash = on ? null : '7 5';
      b += k.computer(x, 284, 140, { dash });
      b += k.rect(x + 8, 294, 58, 30, { fill: C.record, sw: 2, dash });
      b += T(x + 37, 314, 'Money', { size: 12, anchor: 'middle' });
      if (lends) {
        b += k.rect(x + 74, 294, 58, 30, { fill: C.app, sw: 2 });
        b += T(x + 103, 314, 'Jellyfin', { size: 12, anchor: 'middle' });
      }
      b += T(x + 70, 400, name, { size: 15, weight: on ? 700 : 400, anchor: 'middle' });
    });
    b += k.phone(80, 432, 40);
    b += T(140, 462, 'Dee’s phone opens things.', { size: 16 });
    b += T(140, 486, 'It doesn’t lend or keep.', { size: 16 });
    b += k.rect(70, 536, 18, 18, { fill: C.record, sw: 2 });
    b += T(98, 551, 'Money is kept by the group: a copy on every computer.', { size: 16 });
    b += k.rect(70, 566, 18, 18, { fill: C.app, sw: 2 });
    b += T(98, 581, 'Jellyfin is lent by Ana: it lives on her computer.', { size: 16 });
    b += k.arrow(565, 672, 565, 580, { sw: 3 });
    b += `<text x="600" y="698" font-family="${k.MONO}" font-size="16" text-anchor="end" fill="blue" text-decoration="underline">group.svrnme.sh/#…</text>`;
    b += T(40, 698, 'A link is how anything crosses an edge.', { size: 17, weight: 700 });

    b += k.heading(640, 180, 520, 2, 'Two kinds of thing');
    b += k.rect(770, 206, 190, 44, { fill: C.record });
    b += T(782, 234, 'Kept by the group', { size: 17, weight: 700 });
    b += k.rect(970, 206, 190, 44, { fill: C.app });
    b += T(982, 234, 'Lent by someone', { size: 17, weight: 700 });
    let y = 250;
    for (const [label, kept, lent, h] of [
      ['Where', 'on every computer in the group', 'on the lender’s computer', 62],
      ['Opens', 'while any of them is on', 'while that one is on', 62],
      ['Open to', 'that group', 'whoever the lender chose', 62],
      [
        'Terms',
        'the same for everyone in it',
        'the lender’s: how many at once, what is held back, a page or an address',
        100,
      ],
      ['What you put in', 'everyone in the group sees', 'the lender sees', 62],
    ]) {
      b += T(640, y + 26, label, { size: 15, weight: 700 });
      b += k.para(782, y + 26, kept, { w: 170, size: 15 });
      b += k.para(982, y + 26, lent, { w: 170, size: 15 });
      y += h;
      b += k.line(640, y, 1160, y, { sw: 1 });
    }
    b += k.lit(640, 652, 'A computer answers only while it is on.', 20);
    b += T(640, 698, 'Every request carries a key someone vouched for.', {
      size: 17,
      weight: 700,
    });

    draw(
      'model-nouns.svg',
      W,
      H,
      b,
      'svrngs: five nouns and two kinds of thing',
      'A group called House holds three computers and a phone. Money is kept by the group: a copy is on every computer, so it opens while any of them is on, it is open to that group, and everyone in the group sees what you put in. Jellyfin is lent by Ana: it is on her computer, it opens while that computer is on, it is open to whoever Ana chose on her terms, and Ana sees what you put in. A phone opens things and does not lend or keep. A link crosses the group’s edge. A computer answers only while it is on, and every request carries a key someone vouched for.',
    );
  }

  // ==========================================================================
  // 2 — the layers
  // ==========================================================================
  {
    const W = 1200,
      H = 850;
    let b = k.band(
      W,
      'Three layers, one direction.',
      'Each layer uses only what is under it.',
      2,
      3,
    );

    b += k.rect(40, 172, 1120, 168, { fill: C.paper });
    b += T(58, 204, 'Built on the model', { size: 22, weight: 900 });
    b += T(58, 228, 'Uses what any app gets, and nothing private.', { size: 15 });
    b += chips(
      58,
      246,
      [
        'Money',
        'Events',
        'House rules',
        'Movie Night',
        'Magnets',
        'Taste',
        'Spot',
        'Doc',
        'Pantry',
        'the model kit',
        'Grapevine',
      ],
      C.app,
    );
    b += chip(58, 290, 'Give = a lent thing + copies kept by the group + a handover', C.app, {
      dash: '7 5',
    }).s;
    b += k.arrow(600, 340, 600, 372);
    b += T(616, 362, 'uses', { size: 14, mono: true });

    b += k.door(40, 372, 1120, 244);
    b += T(58, 404, 'The model', { size: 22, weight: 900 });
    b += T(190, 404, 'Five nouns, two kinds of thing, three rules.', { size: 15 });
    [
      [
        'You',
        C.people,
        ['your devices', 'programs on this computer', 'this WiFi', 'code a thing runs'],
      ],
      [
        'Kept by the group',
        C.record,
        ['apps in the group’s folder', 'the record', 'the database', 'the group’s folder'],
      ],
      [
        'Lent by someone',
        C.app,
        ['a page on a port', 'a port for a program', 'a model or a tool', 'the lender’s terms'],
      ],
      [
        'A link',
        C.wire,
        ['an invitation', 'your own device', 'a guest', 'another group', 'an address'],
      ],
    ].forEach(([name, fill, items], i) => {
      const x = 58 + i * 272;
      b += k.rect(x, 424, 256, 174, { fill: C.paper, sw: 2 });
      b += k.rect(x, 424, 256, 32, { fill, sw: 2 });
      b += T(x + 12, 446, name, { size: 16, weight: 700 });
      items.forEach((item, j) => (b += T(x + 12, 480 + j * 24, item, { size: 15 })));
    });
    b += k.arrow(600, 616, 600, 648);
    b += T(616, 638, 'stands on', { size: 14, mono: true });

    b += k.rect(40, 648, 1120, 116, { fill: C.paper });
    b += T(58, 680, 'What the model stands on', { size: 22, weight: 900 });
    b += T(58, 704, 'The model is true without naming these. Each could be swapped.', { size: 15 });
    b += chips(
      58,
      718,
      [
        'relays',
        'the page a link opens',
        'running programs: keep, run, the Keeper',
        'approving what answers on a port',
      ],
      C.wire,
    );

    draw(
      'model-layers.svg',
      W,
      H,
      b,
      'svrngs: three layers, and dependencies that point one way',
      'Three layers, top to bottom. Built on the model: Money, Events, House rules, Movie Night, Magnets, Taste, Spot, Doc, Pantry, the model kit and Grapevine use what any app gets and nothing private; Give is a composition, a lent thing plus copies kept by the group plus a handover. The model: you (your devices, programs on this computer, this WiFi, code a thing runs), things kept by the group (apps in the group’s folder, the record, the database, the group’s folder), things lent by someone (a page on a port, a port for a program, a model or a tool, on the lender’s terms), and links (an invitation, your own device, a guest, another group, an address). What the model stands on: relays, the page a link opens, running programs, and approving what answers on a port. Each layer uses only what is under it.',
    );
  }

  // ==========================================================================
  // 3 — the links
  // ==========================================================================
  {
    const W = 1200,
      H = 800;
    let b = k.band(
      W,
      'A link is how anything crosses an edge.',
      'Each kind says who it lets in, for how long, and how many.',
      3,
      3,
    );
    for (const [x, head] of [
      [40, 'the link'],
      [480, 'what it crosses, and as whom'],
      [820, 'how long, how many'],
    ])
      b += T(x, 176, head, { size: 14, weight: 700 });
    b += k.line(40, 188, 1160, 188);
    [
      [
        'An invitation',
        'into a group',
        'as a new person, under the name they give',
        'A day, while the computer that made it is on. Everyone who opens it, until it is closed.',
      ],
      ['A link for your own device', 'onto a device', 'as you', 'A day. Send it to nobody else.'],
      [
        'A guest’s link',
        'for a guest',
        'as one person’s guest, to what that person lends',
        'One guest, once, within a day. The visit lasts 6, 24 or 48 hours.',
      ],
      [
        'A library’s link',
        'to another group',
        'naming nobody, to one lent thing',
        'Until its lender stops it. Any computer that keeps it, up to the lender’s limit.',
      ],
      [
        'An address',
        'to one thing',
        'nobody new: it opens for whoever is already let in',
        'It does not end, and lets nobody in by itself.',
      ],
      ['An open', 'into your own browser', 'as you, on this computer', 'A minute, once.'],
    ].forEach(([name, edge, as, lasts], i) => {
      const y = 196 + i * 78;
      const w = Math.round(k.width(name, 16) * 1.1) + 24;
      b += k.rect(40, y + 16, w, 36, { fill: C.lit });
      b += T(52, y + 40, name, { size: 16, weight: 700 });
      b += k.arrow(340, y + 34, 462, y + 34);
      b += k.line(400, y + 10, 400, y + 58, { sw: 5 });
      b += T(480, y + 28, edge, { size: 16, weight: 700 });
      b += k.para(480, y + 50, as, { w: 320, size: 15 });
      b += k.para(820, y + 28, lasts, { w: 330, size: 15 });
      b += k.line(40, y + 78, 1160, y + 78, { sw: 1 });
    });
    b += T(40, 704, 'Past the edge, every request still carries a key someone vouched for.', {
      size: 17,
      weight: 700,
    });

    draw(
      'model-links.svg',
      W,
      H,
      b,
      'svrngs: each kind of link, and the edge it crosses',
      'Six kinds of link, each crossing one edge. An invitation lets a new person into a group, for a day, everyone who opens it until it is closed. A link for your own device lets you onto another device as you, for a day. A guest’s link lets one guest in, once, as one person’s guest, to what that person lends, for 6, 24 or 48 hours. A library’s link opens one lent thing to another group, naming nobody, until its lender stops it. An address opens one thing for whoever is already let in, and lets nobody in by itself. An open lets your own browser onto your home page on this computer, once, within a minute.',
    );
  }
}

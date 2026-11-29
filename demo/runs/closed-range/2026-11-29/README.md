# A closed range answered to its end, in the Mac's WebKit, 2026-11-29

Why a `<video>`'s or `<audio>`'s closed range longer than a part,
`bytes=N-<end>`, is still answered as one part of 2 MiB, the one answer
svrngs gives shorter than its ask (`web/lend.js` `bounded`; DESIGN §11,
risk 4), when an open range now runs to the file's end.

WebKit on a Mac plays through the system's media stack, as a phone's
Safari does, and asks closed ranges. The measurement of 2026-10-06
(`demo/runs/u5/2026-10-06-seek-stall/`, `tried-closed-whole`) found it read
18-40 MB of such an answer through; there the door was asked for the whole
range at once and sent it ahead of the reading. The question here: does it
still, when the answer is a stream that asks the door for nothing its
reader has not asked for (`counted`)?

## What was run

This Mac (macOS 27.2.1, 12 cores, load 3-8), Playwright 1.59.1's WebKit as
an iPhone, no link pacing, one test at a time:

    cargo test -p svrngs-node --test conformance seeks_back_to_back::on_a_phone_with_the_wildcard::webkit

the canary's 64 MiB file played as sound and sought twenty times, 250 ms
apart, through two lends' workers. `base*` is the worker as it is; `variant*`
is with `variant.patch` on it: a long closed range's first part 256 KiB
and its answer run on to the end it named, as an open range's is. Each
`.txt` is one run's every range, per lend, from the worker's trace: when
asked, the range, read whole or cancelled, the bytes read, the ms, and the
parts asked of the door after the first.

| run | last seek played again, ms (Bo's lend, Sam's) | MB read (Bo's, Sam's) | largest single answer read |
|---|---|---|---|
| base-seeks-1 | 533, 528 | 88, 88 | 2.1 MB |
| base2-seeks-1 | 532, 528 | 88, 92 | 2.1 MB |
| base2-seeks-2 | 528, 536 | 87, 88 | 2.1 MB |
| variant-seeks-1 | 416, 505 | 148, 150 | 67.0 MB |
| variant-seeks-2 | 514, 690 | 132, 146 | 67.0 MB |
| variant-seeks-3 | 367, 974 | 129, 181 | 67.0 MB |

The test took 69-91 s as it is and 145 s with the variant.

## What it shows

- **It reads a long answer through.** Answered to its end, WebKit read
  `bytes=9954-67043327` whole, 67,033,374 bytes, in every variant run, and
  while seeking read answers of 15-18 MB whole (`variant-seeks-1.txt`:
  18,087,936 bytes in 2,033 ms; 15,204,352 in 1,038 ms; 16,056,320 in
  1,080 ms) where it cancelled others after 2-4 MB. Nothing was sent ahead
  of its reading: it asked for every part. As it is, no answer is over
  2 MiB, and it asks on, or elsewhere, from each.
- **So a lender sends half as much again**, 129-181 MB a lend against
  87-92 MB, for the same twenty seeks.
- **The seek is no faster for it and less even**: 367-974 ms against
  528-536 ms, on a link of this computer's own that carries a 2 MiB part
  in 150 ms. At a phone's 2 MB/s (the 2026-10-06 link), an 18 MB answer
  it reads through is nine seconds of the link.

WebKit asks again from wherever an answer stops, so the short answer
costs it nothing but the asks. The answer stays one part.

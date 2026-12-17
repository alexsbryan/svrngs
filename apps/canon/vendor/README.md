# Vendored: canon, as plain JavaScript

House rules decides nothing itself: every answer is canon-core's. This is
canon-core, with the door's reader of a house's approvals
(`apps/canon/reader`, canon-institution's reading of the room a house
adopted), at canon release 0.8.0 and 11 commits on, the commit that reader
pins, built to wasm and through binaryen's `wasm2js` to one JavaScript module, so it runs under a carried page's
policy, which grants no `'wasm-unsafe-eval'` (svrn-docs
`rings/current/WHAT_RUNS_AS_YOU.md` §6). Nothing is fetched at run time.

| | |
|---|---|
| canon | `a015c5fa8c60dfd0ad6f4810605fd7e14f223c0d`, release 0.8.0 and 11 commits after tag `v0.8.0` (github.com/alexsbryan/canon), as `apps/canon/reader/Cargo.toml` pins it |
| built by | `apps/canon/build.sh --vendor`, from `apps/canon/build/` |
| with | rustc 1.95.0, `wasm32-unknown-unknown`; binaryen 133 (`wasm-opt`'s lowerings, then `wasm2js -O`) |
| proven | canon's 18 fixture replays, every step equal across canon-cli, the wasm and this file; the reader's cases (`apps/canon/reader/cases.json`) answered alike by the reader, the wasm and this file; canon's governance bar and canon-core's tests, its share rule's among them, all at that commit (`apps/canon/build.sh`; first proven at 0.3.0 in svrn-docs `rings/demo/runs/canon/2026-10-16/`) |

- `canon.js` is the module `wasm2js` wrote, unchanged.
- `call.mjs` is the glue, `bind(exports)` to `call(request)`, copied from
  `apps/canon/build/call.mjs`.
- `LICENSE` is canon's, the GNU AGPL 3.0.

`canon.test.mjs` checks each file against its sha256 below, and fails on one
byte changed:

| file | sha256 |
|---|---|
| `canon.js` | `569a229bfdf6e848f7ca85eb1424062ac986c6c8a2d38a8d94c51ed79395d6f6` |
| `call.mjs` | `b869be78c4b4682151e640680c32ac8c95b1cab3ad46e2e72fb92c2a96cc7952` |
| `LICENSE` | `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0` |

To build it again and check it is these bytes:

    apps/canon/build.sh --vendor
    git diff --exit-code apps/canon/vendor

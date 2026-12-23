# Vendored: canon, as plain JavaScript

House rules decides nothing itself: every answer is the build the door asks.
This is Eudoxia's group fold, through octavia, with canon-core judging each
proposal inside it, and House rules' reader of a house's record
(`apps/house-rules/reader`), at the octavia that reader pins and the canon
that octavia names, built to wasm and through binaryen's `wasm2js` to one JavaScript module, so it runs under a carried page's
policy, which grants no `'wasm-unsafe-eval'` (svrn-docs
`rings/current/WHAT_RUNS_AS_YOU.md` §6). Nothing is fetched at run time.

| | |
|---|---|
| octavia | `8dc2c34d0fb3366933139e21ddf41d22ad26cb3e` (github.com/alexsbryan/octavia), as `apps/house-rules/reader/Cargo.toml` and `apps/house-rules/build/Cargo.toml` pin it; Eudoxia `c0e917e3b27cedf67c7adf112f8f0a7c93955824` through it (`apps/house-rules/build/Cargo.lock`) |
| canon | `78ded060714dea982860fcfb13d7efcc3db2c6d0`, release 0.8.0 and 47 commits after tag `v0.8.0` (github.com/alexsbryan/canon), the commit octavia names (`apps/house-rules/build.sh` `PIN`) |
| built by | `apps/house-rules/build.sh --vendor`, from `apps/house-rules/build/` |
| with | rustc 1.95.0, `wasm32-unknown-unknown`; binaryen 133 (`wasm-opt`'s lowerings, then `wasm2js -O`) |
| proven | canon's 18 fixture replays, every step equal across canon-cli, the wasm and this file; the reader's cases (`apps/house-rules/reader/cases.json`) answered alike by the reader, the wasm and this file; canon's governance bar and canon-core's tests, its share rule's among them, all at that commit (`apps/house-rules/build.sh`; first proven at 0.3.0 in svrn-docs `rings/demo/runs/canon/2026-10-16/`) |

- `canon.js` is the module `wasm2js` wrote, unchanged.
- `call.mjs` is the glue, `bind(exports)` to `call(request)`, copied from
  `apps/house-rules/build/call.mjs`.
- `LICENSE` is canon's, the GNU AGPL 3.0.

`canon.test.mjs` checks each file against its sha256 below, and fails on one
byte changed:

| file | sha256 |
|---|---|
| `canon.js` | `ac825f13e1a08f9d5ef6dd803f369b0b5e94c8207fcc3549fb3d6ec97ed85216` |
| `call.mjs` | `b869be78c4b4682151e640680c32ac8c95b1cab3ad46e2e72fb92c2a96cc7952` |
| `LICENSE` | `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0` |

To build it again and check it is these bytes:

    apps/house-rules/build.sh --vendor
    git diff --exit-code apps/house-rules/vendor

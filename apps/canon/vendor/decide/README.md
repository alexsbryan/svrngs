# Vendored: eudoxia's lean group engine, as plain JavaScript

Group rules decides nothing itself. What a group agreed about the things shared with it, and the answer to any use of
one, is eudoxia's lean engine (`community/src/group.rs`: `fold`, `layers`, `check`), the same functions the lending
computer's door runs (crates/svrngs-node/src/door/house.rs). Its folded state holds everything the page shows: every
proposal, a change of how the group decides among them, and each answer with who gave it and why. It is built to wasm
and through binaryen's `wasm2js` to one JavaScript module, so it runs under a carried page's policy, which grants no
`'wasm-unsafe-eval'`. Nothing is fetched at run time.

| | |
|---|---|
| eudoxia | `66b03d4`, branch `group-settings` (github.com/alexsbryan/eudoxia), its canon at `a015c5f` |
| built by | `community/wasm/build.sh` in eudoxia, which runs every vector below through both builds; the same bytes from any checkout |
| with | rustc 1.95.0, `wasm32-unknown-unknown`; binaryen 133 (`wasm-opt`'s lowerings, then `wasm2js -O`) |

- `decide.js` is the module `wasm2js` wrote, unchanged; it names no `WebAssembly` and no `eval`.
- `call.mjs` is the glue, eudoxia's `community/wasm/call.mjs`: `bindGroup(exports)` to the engine's
  `group({fold}|{layers}|{check})`, the build's only calls.
- `conformance/group.json` holds eudoxia's lean vectors, `{provenance, vectors}`, inputs and answers as JSON
  (`community/tests/conformance/group.json`): the page's tests (lends.test.mjs, roles.test.mjs) reproduce the pages
  and curator ones from the entries the page writes, and the door's (door/house_vectors_tests.rs) reads every one.
- `LICENSE` is eudoxia's notice: the GNU AGPL 3.0 or later.

`canon.test.mjs` checks each file against its sha256 below, and fails on one byte changed:

| file | sha256 |
|---|---|
| `decide.js` | `c7886812a91299d5d77c702d5e6fb48e650d97fa66dccf56fc84088ba57525af` |
| `call.mjs` | `be7e2fe6c4dac3da2c53641f885ae1be5adba311c7d0b5b8e2f153a5e521670d` |
| `conformance/group.json` | `c528b564c6c991233169e3003eba0ecb462c348cb62bb4c62f675908ccbfdeff` |
| `LICENSE` | `397befd3e8c63bd5f801e34e431d62645b0b6532f3171903822caaa668debe62` |

To vendor it again: run eudoxia's `community/wasm/build.sh`, copy `target/decide/{decide.js,call.mjs}` and
`tests/conformance/group.json` here, and write their sha256s above.

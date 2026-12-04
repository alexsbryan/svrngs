# V1.18.0 — mixed-release scenes

**Both passed** on macOS on 4 December 2026, at V1.18.0's own commit,
`fa31ef2d`, after its release, under the gate lock, one after the other.

## The mixed scene: beside V1.13.3

Ana and Cy ran V1.18.0, and Bo began on V1.13.3 (`7effd03a`), the last
release with no app databases (DESIGN §7).

```sh
sh crates/svrngs/tests/scenes/last-release.sh
lockf -k /tmp/svrngs-gate.lock \
  cargo test -p svrngs --test scenes mixed::mixed::chromium -- --ignored --nocapture
```

`test mixed::mixed::chromium ... ok`, in 20.06 s.

## The mixed record: beside V1.17.1

Bo's computer ran V1.17.1, and Ana's, Cy's, Dee's, Eve's and Fay's ran
V1.18.0. Each copy agreed on who stands after Ana removed Dee and Eve,
whichever build passed the cuts on, and whatever `v` a cut's line stated on
its way (`crates/svrngs/tests/scenes/mixed_record.rs`).

```sh
sh crates/svrngs/tests/scenes/last-release.sh v1.17.1
lockf -k /tmp/svrngs-gate.lock \
  cargo test -p svrngs --test scenes mixed_record::mixed_record::chromium -- --ignored --nocapture
```

`test mixed_record::mixed_record::chromium ... ok`, in 22.02 s.

V1.17.1 recorded neither scene.

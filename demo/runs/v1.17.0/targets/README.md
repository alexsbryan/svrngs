# V1.17.0 candidate — database tests on the four release targets

Run on 2 December 2026 against `2c71bb1d1c892e152e056794244dce52a0cf3641`.
Each target ran 137 tests, failed none, and reported 11 ignored tests.
The runners raised the open-files limit to 10,240.

| Target | Run on | Verdict |
|---|---|---|
| `aarch64-apple-darwin` | Apple silicon, native | Passed |
| `x86_64-apple-darwin` | Apple silicon, Rosetta | Passed |
| `aarch64-unknown-linux-musl` | Alpine 3.22, Podman Linux VM | Passed |
| `x86_64-unknown-linux-musl` | Alpine 3.22, Podman Linux VM with Rosetta | Passed |

For each Mac target: `cargo test --locked --release -p svrngs-db --target
<target>`. For each Linux target: `cargo zigbuild --locked --release -p
svrngs-db --tests --target <target> --message-format=json`, with the target's
`RUSTFLAGS` set to `-C link-arg=-pie`. The runner copied the 17 reported
test executables into a read-only mount and ran each in
`podman run --platform linux/arm64` or `--platform linux/amd64`, checking
`uname -m` inside both containers.

The Linux x86-64 release archive also unpacked and started in the x86-64
container. It included `svrngs-keeper`, reported `svrngs 1.17.0 (2c71bb1d)`,
answered `svrngs ask /v1/groups`, and printed its home URL with
`svrngs open --print`. This run did not exercise the Steam Deck's login
service or Remote Play.

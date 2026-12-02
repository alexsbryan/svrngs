# Work on svrngs

Use the Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml)
and the Node version in [`.nvmrc`](.nvmrc).

## Prepare a checkout

From the repository root, get cr-sqlite's source and Rust dependencies once
per checkout or worktree. The build itself does not fetch them:

```sh
git submodule update --init
cargo fetch --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml
```

### Windows x64

Install Git, Rust through rustup with the `x86_64-pc-windows-msvc` host,
and Visual Studio Build Tools with **Desktop development with C++** and
the Windows SDK. Run the checkout preparation above in PowerShell, then:

```powershell
cargo build --locked --release -p svrngs --target x86_64-pc-windows-msvc
.\target\x86_64-pc-windows-msvc\release\svrngs.exe open
```

The `windows-probe` workflow also uploads an unsigned build for testers.
See the [Windows quickstart](docs/guide/start.md#set-up-windows-x64)
for joining a group and reopening the home page.

## Run the checks

```sh
npm ci --prefix web
scripts/check.sh
```

See [Checks](docs/CHECKS.md) for focused commands and the
[Linux container gate](scripts/gate/README.md) for running the whole suite.
[`scripts/lean_check.py`](scripts/lean_check.py) holds the code to a line budget.

To try a change on your own home page with your real groups, run
`scripts/dev.sh`: on a Mac, your login svrngs then runs this checkout's
build, until `scripts/dev.sh off`.

To work on the group’s page in `web/`, run `scripts/build-web.sh`, then
`node web/tests/dev.mjs`. It prints how to open the local HTTPS page in Chrome
and point a group at it. Safari can’t save there ([why](demo/runs/security/2026-11-02-webkit-partition/README.md)).
Format JavaScript with `web/node_modules/.bin/oxfmt '**/*.{js,mjs,cjs}'`.
To skip formatting-only commits in `git blame`, set
`git config blame.ignoreRevsFile .git-blame-ignore-revs` once.

Some files were forked from commonwealth-ai. The build doesn’t depend on that
checkout. To compare the originals, check it out at `~/dev/commonwealth-ai`
or set `COMMONWEALTH_AI` to its path and run `scripts/ports.py`.
`scripts/principles_check.py --sync` re-pins [`docs/principles/`](docs/principles/).

[North star](NORTH_STAR.md) · [Overview](docs/OVERVIEW.md) · [Design](docs/DESIGN.md) · [Architecture](ARCHITECTURE.md) · [Plan](docs/PLAN.md) · [Agent instructions](AGENTS.md)

The original Discord expense bot is at tag `e0-bot`.
svrngs is licensed under [AGPL-3.0-or-later](LICENSE).

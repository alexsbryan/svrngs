# Work on svrngs

You need Rust 1.95.0 (pinned in [`rust-toolchain.toml`](rust-toolchain.toml),
so rustup picks it up) and Node 24 (in [`.nvmrc`](.nvmrc)).

## Prepare a checkout

From the repository root, once per checkout or worktree, get cr-sqlite's
source and Rust dependencies. The build doesn't fetch them itself:

```sh
git submodule update --init
cargo fetch --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml
```

### Windows x64

Install Git, Rust through rustup with the `x86_64-pc-windows-msvc` host,
and Visual Studio Build Tools with **Desktop development with C++** and
the Windows SDK. Prepare the checkout as above in PowerShell, then:

```powershell
cargo build --locked --release -p svrngs --target x86_64-pc-windows-msvc
.\target\x86_64-pc-windows-msvc\release\svrngs.exe open
```

The `windows-probe` workflow also uploads an unsigned build for testers.
The [Windows quickstart](docs/guide/start.md#set-up-windows-x64) covers
joining a group and reopening the home page.

## Run the checks

```sh
npm ci --prefix web
scripts/check.sh
```

A change is done when `scripts/check.sh` exits 0. While you work,
`scripts/check.sh --touched` runs only what your change can reach, and
[Checks](docs/CHECKS.md) lists the focused commands. To run the whole
suite on a Linux computer with nothing installed, use the
[container gate](scripts/gate/README.md). The check also holds the code to
a line budget ([`scripts/lean_check.py`](scripts/lean_check.py)).

A pull request runs the same checks on GitHub: the fast and touched tiers
on every push, the whole check once it is ready for review and again
when a maintainer adds the `whole-check` label, and, for a
change to the home page, pictures of it before and after. One comment on
the pull request says what came of them and what needs a maintainer's
yes ([Pull requests](docs/CHECKS.md#pull-requests)).

Format JavaScript with `web/node_modules/.bin/oxfmt '**/*.{js,mjs,cjs}'`.
To skip formatting-only commits in `git blame`, run
`git config blame.ignoreRevsFile .git-blame-ignore-revs` once.

## Try a change

On a Mac, `scripts/dev.sh` makes your login svrngs run this checkout's
build, with your real groups, until `scripts/dev.sh off`.

To work on the group's page in `web/`, run `scripts/build-web.sh`, then
`node web/tests/dev.mjs`. It prints how to open the local HTTPS page in
Chrome and point a group at it. Safari can't save there.

## Read more

- [Overview](docs/OVERVIEW.md): three pictures of svrngs, from what you get to the code.
- [How svrngs works, on one page](docs/MODEL.md): the model behind the guide.
- [North star](NORTH_STAR.md): the three principles every change answers to.
- [Design](docs/DESIGN.md): the rules for how svrngs is built.
- [Architecture](docs/ARCHITECTURE.md): where things live in the code.
- [Plan](docs/PLAN.md): the order of work.
- [Agent instructions](AGENTS.md): what coding agents here are held to.

## Licensing

svrngs is free software under [AGPL-3.0-or-later](LICENSE), and it stays
that way: every contribution is always available under the license the
project uses on the day you submit it, or another OSI-approved open-source
license. The contributor agreement writes that promise down.

Contributions are covered by a Contributor License Agreement
([CLA.md](CLA.md)), the standard Harmony agreement (v1.0). You keep your
copyright. You grant the maintainer a broad license, including the right to
offer svrngs under other licenses alongside the AGPL, and in return svrngs
stays open source. Everyone signs the same document.

You sign once, the first time you open a pull request: a bot comments on it,
and you reply with exactly

> I have read the CLA Document and I hereby sign the CLA

It records your signature against your GitHub account and covers all your
later pull requests. If you contribute as part of your job, your employer may
own the work: use the Entity agreement in the same file, or have your
employer sign it.

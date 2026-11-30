# Package managers — scope for later work

Status: scoped 2026-11-29. The svrngs facts below were read in the code that
day. Homebrew's were checked that day under Homebrew 7.0.16 on Linux, with a
formula over V1.15.0's release files in a local tap: install, `brew test`,
`brew style` and `brew audit --strict --online` passed, and a planted
checksum was refused. Not yet run under Homebrew on a Mac. What the other
package managers require is from memory: check before building. The
first-run step is built (`crates/svrngs/src/login.rs`), and tested with
this build's svrngs in a package manager's layout on macOS and Linux
(`crates/svrngs/tests/install.rs`); under Homebrew itself it is not yet
run.

## Why

Today svrngs arrives by one pasted line (`web/install.sh`) or, on Arch, by a
package built from this repository (`packaging/arch/`). A package manager a
person already uses is a shorter road for them, and Windows will need one.
Each target gets the route native to it; no target is made to install a
tool it does not ship before svrngs works.

## What a package cannot do

The pasted line does more than place a program: it joins the group from the
link in the line, and its svrngs ends up kept running at login (a
LaunchAgent on macOS, a systemd user unit on Linux), with an opener in
Applications and the home page open, signed in. A package manager carries
no invite link, and its install step should start nothing.

## The prerequisite: one first-run step

`svrngs open`, or bare `svrngs`, on an install that nothing keeps at login,
keeps svrngs running at login in that system's own way, puts the opener in
place, says so, and opens the home page (`crates/svrngs/src/login.rs`;
`cli.rs` `restart`). `web/install.sh` and every package end the same way,
through the same code: the line no longer writes svrngs's entry or its
opener.

svrngs writes its own login entry rather than use a package manager's
service runner: it restarts itself by a fixed name (`sh.svrnme.svrngs` and
`svrngs.service`, `crates/svrngs/src/cli.rs` `restart`), and a runner such
as `brew services` would register another. The entry points at the
program as the person's PATH has it (Homebrew's `bin/svrngs`, a link
Homebrew moves to each new version), so an upgrade moves nothing and
svrngs knows no package manager's layout.

It runs only for a svrngs a package installed (the `updated-by` marker) or
the pasted line did (the `release` record, which the line's `--uninstall`
takes away), never for a build run by hand or a test's own binary. An
entry that runs svrngs over another data folder, or that svrngs cannot
read, is left as it is; one over this data folder that is not loaded is
loaded. On Linux svrngs asks systemd for the unit it knows when the
person's home has none, so on Arch the package's own unit stays, and the
first `svrngs` enables it.

It put 126 lines of Rust in svrngs against 8 leaving `web/install.sh`
(`python3 scripts/lean_check.py`, 29,641 to 29,759).

A package manager that removes svrngs leaves the entry and the opener,
which are in the person's home, so both hold while the program is gone
and work again when it is back. On macOS the entry runs the program by a
line that exits 0 without it, and launchd, told to start svrngs again
only after another exit, tries no more until the next login or the next
`svrngs`; the opener says svrngs is not on this Mac and offers to remove
itself and the entry, which only the person's yes does
(`crates/svrngs/src/login.rs` `WHILE_THERE`, `opener.sh`; the launchd
half seen on macOS 27.2 with an agent of another label). On Linux the
menu's entry names the program by `TryExec`, so a menu shows svrngs only
while the program is there, and systemd gives a unit whose program is
gone up after five starts. An entry the pasted line wrote before this
stays as it is: that line's `--uninstall` removes it.

## The flow from any package

1. Install with the manager.
2. `svrngs open`: svrngs starts, stays running at login, and the home page
   opens.
3. Paste the invite link under "Join a group from a link", or make a group.
4. The manager updates svrngs. A package installs the marker
   `../lib/svrngs/updated-by` beside the program
   (`crates/svrngs-node/src/update.rs` `UPDATED_BY`), and `svrngs update`
   then says how to update with that manager.

The invite page offers both roads: the pasted line as now, and, for someone
who has svrngs already, pasting the link on their home page.

## Channels, in order

| Order | Channel | Who it reaches | What it takes |
|---|---|---|---|
| 1 | Homebrew, a tap of our own | Mac developers and self-hosters, the main audience; Linux Homebrew users | A formula over the four release files `scripts/build-release.sh` already builds; a bump at each release |
| 2 | AUR | Arch and Omarchy | Publishing the package there is already; today a person clones this repository to build it |
| 3 | A Nix flake | NixOS self-hosters | A flake in this repository; no registry to satisfy |
| 4 | .deb and .rpm, from signed repositories of our own | Ubuntu, Debian, Fedora | The most work: both formats and two signed repositories. The Linux builds are static, so the packages are thin. Wait for demand |
| With Windows | winget, then Scoop | winget ships with Windows 10 and 11 | An installer and a manifest sent to Microsoft's repository (`docs/WINDOWS_SCOPE.md`) |

Not planned:

- Flatpak and Snap. svrngs reads which program answers on a local port; a
  sandbox is in the way of that.
- Homebrew's main repository, for now. It builds from source and has a bar
  for projects that submit themselves. A tap has neither.
- `cargo install`, an npm wrapper, a Docker image.

## Homebrew, sized

About a day of work, most of it the first-run step.

| Piece | Size |
|---|---|
| The formula: four URLs and checksums, installs `svrngs`, `svrngs-keeper` and the `updated-by` marker | 53 lines, written and tested; its one home is the tap |
| A public tap repository, named `homebrew-<name>` as Homebrew requires | the operator creates or approves it, and names it |
| The bump at each release: rewrite the formula's four URLs and checksums from the signed `SHA256SUMS`, push the tap. `brew bump-formula-pr` cannot do a formula with a URL per system | a small script in the tap, as `svrngs-omarchy` bumps itself |
| The first-run step | built |
| Tests | the formula under Homebrew on Linux in the gate container; one run by hand on a clean Mac |

The install line is the whole name, `brew install <owner>/<tap>/svrngs`.
Homebrew trusts a tap of ours only when told to, and the whole name is how
a person tells it; `brew upgrade svrngs` then works by the short name.

After `brew upgrade`, nothing restarts a running older svrngs until the
person runs a svrngs command (`crates/svrngs/src/help.txt`, `restart`) or
logs in again, and until then it cannot run the newer `svrngs-keeper`
beside it (`crates/svrngs-node/src/plan/run.rs`). So a packaged svrngs
keeps, as it starts, which file it runs from, and when its keeper does not
answer it and another file is at that path, or none, it exits 75 and its
login entry starts the new one (`plan/run.rs` `replaced`). The one started
runs from the file there is, so a pair that stays mismatched restarts
nothing: it says the package's own words for installing it again. Tested
on its decision (`crates/svrngs-node/tests/update.rs`), not yet across a
real upgrade.

## Code signing on macOS

Not needed for Homebrew. macOS quarantines what a browser or an app
downloads; `curl` and a Homebrew formula set no such mark, which is why the
pasted line works today. Apple Silicon wants at least a local signature on
every program, and the Rust build adds one.

It is needed for anything a person downloads and double-clicks: a Homebrew
cask, a `.dmg`, a `.pkg`. That takes an Apple Developer account, a
Developer ID certificate, and signing and notarizing in
`scripts/release.sh`, one more thing the operator signs at a release. Do it
when a double-click Mac installer is wanted.

## What every channel costs

A packaged svrngs does not update itself, so a channel that falls behind
leaves its people on an old release. Each channel is bumped by the release
script at every release, as the Arch package is
(`scripts/arch-package.py`). Few channels, each kept current.

## The operator's decisions when this starts

- The tap repository's name, and creating it.
- Whether to sign and notarize for macOS, and when.

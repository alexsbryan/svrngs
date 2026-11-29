# Package managers — scope for later work

Status: scoped 2026-11-29, not started. The svrngs facts below were read in
the code that day. What each package manager requires is from memory, not
checked against its own documentation: check before building.

## Why

Today svrngs arrives by one pasted line (`web/install.sh`) or, on Arch, by a
package built from this repository (`packaging/arch/`). A package manager a
person already uses is a shorter road for them, and Windows will need one.
Each target gets the route native to it; no target is made to install a
tool it does not ship before svrngs works.

## What a package cannot do today

The pasted line does more than place a program: it joins the group from the
link in the line, keeps svrngs running at login (a LaunchAgent on macOS, a
systemd user unit on Linux), adds an opener to Applications, and opens the
home page signed in. A package manager carries no invite link, and its
install step should start nothing.

Keeping svrngs running at login is set up only in `web/install.sh`'s shell
(and again in `packaging/arch/svrngs.service`). Every new package would
copy it a third time.

## The prerequisite: one first-run step

`svrngs open`, on an install that has never run, keeps svrngs running at
login in that system's own way and opens the home page. `web/install.sh`
and every package then end the same way, through the same code.

svrngs writes its own login entry rather than use a package manager's
service runner: it restarts itself by a fixed name (`sh.svrnme.svrngs` and
`svrngs.service`, `crates/svrngs/src/cli.rs` `restart`), and a runner such
as `brew services` would register another. The entry points at the
package's stable path for the program (Homebrew's `opt` path), so an
upgrade moves nothing.

This moves code from shell into svrngs, so it will ask for a size-budget
raise; it has not been sized.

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
| The formula: four URLs and checksums, installs `svrngs`, `svrngs-keeper` and the `updated-by` marker | about 40 lines |
| A public tap repository | the operator creates or approves it, and names it |
| `scripts/release.sh`: rewrite the formula's version and checksums, push to the tap | small |
| The first-run step | the real work; a budget raise |
| Tests | the formula under Homebrew on Linux in the gate container; one run by hand on a clean Mac |

To check while building: after `brew upgrade`, a running older svrngs is
restarted onto the new one by the next svrngs command a person runs
(`crates/svrngs/src/help.txt`, `restart`). Find whether anything restarts
it when no command is run.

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
- The size-budget raise for the first-run step, once sized.
- Whether to sign and notarize for macOS, and when.

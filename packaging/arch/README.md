# Install svrngs with pacman

This folder builds svrngs as a pacman package from its signed GitHub
release, so pacman installs, updates and removes it like the rest of your
system.

## Build and install

You need this repository and `base-devel`. From the repository's root,
import the key svrngs releases are signed with:

    gpg --import svrngs-release-key.asc

Its fingerprint is `46B4D67C5E6621093BB1AB2B057BF9082AA03CFB`, as
[RELEASES.md](../../RELEASES.md) says. Then build svrngs, install it, and
keep it running whenever you log in:

    cd packaging/arch
    makepkg
    sudo pacman -U "$(makepkg --packagelist | grep /svrngs-bin-)"
    systemctl --user enable --now svrngs

makepkg downloads svrngs from the release and refuses it unless its
signature is by that key and its checksum is the one the release lists.
`svrngs open`, or svrngs in your applications menu, opens your home page.

To keep apps your groups give you, install Podman too
(`sudo pacman -S podman`), then switch on **Allow your groups to run apps on this computer** on
your home page.

## What pacman owns

The `svrngs-bin` package owns `/usr/bin/svrngs`, its one program: svrngs
itself keeps running the apps you run with it. It also owns its service
`/usr/lib/systemd/user/svrngs.service`, its entry in your applications
menu `/usr/share/applications/svrngs.desktop` with its icon
`/usr/share/icons/hicolor/scalable/apps/svrngs.svg`, and
`/usr/lib/svrngs/updated-by`. That last file tells svrngs that pacman
updates it, so svrngs never replaces itself. That's the trade:
`svrngs update` says how to update instead of updating.

Give was once a package of its own, `svrngs-give-bin`. svrngs itself
keeps what your groups give you now, so `svrngs-give-bin` is an empty
package: the update upgrades it, which takes Give's program and service
away with nothing to answer. You can remove it after:
`sudo pacman -R svrngs-give-bin`.

Your groups, lends and keys in `~/.svrngs`, and your groups' folders in
`~/svrngs`, are yours, not pacman's. Installing, updating and removing
leave them as they are.

## Update

Pull this repository, build and install the same way, then run
`svrngs restart`. If you installed Give too, `makepkg -si` updates both
packages, and that takes Give away.

## Remove

Before removing the package, open your home page (`svrngs open`) and choose
**Stop** for any app you don't want this computer to run. Its setup and
files stay in place. Native apps may still start after removal; managed
Linux containers need svrngs installed to start and stop.

    systemctl --user disable --now svrngs
    sudo pacman -R svrngs-bin

## If the install line put svrngs here first

Move that svrngs aside before you install the package, so the packaged one
runs in its place, at the same home page address:

    systemctl --user disable --now svrngs
    mv ~/.local/bin/svrngs ~/.local/bin/svrngs.before-package
    mv ~/.config/systemd/user/svrngs.service ~/.config/systemd/user/svrngs.service.before-package
     mv ~/.local/share/applications/svrngs.desktop ~/.local/share/applications/svrngs.desktop.before-package

An earlier install line also put `~/.local/bin/svrngs-keeper` there.
svrngs no longer uses it, so you can remove it.

An install line run with `--give` also put `~/.local/bin/give` and
`~/.config/systemd/user/give.service` there. svrngs itself keeps what your
groups give you now: run `systemctl --user disable --now give`, then
remove both.

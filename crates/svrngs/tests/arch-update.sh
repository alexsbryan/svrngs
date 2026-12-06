#!/bin/bash
# An Arch computer on the last release's pacman packages updates to this
# build's by packaging/arch/README.md's own steps, run as root in an
# archlinux container booted by systemd (install.rs
# `an_arch_computer_on_the_last_release_s_packages_updates_to_this_one`,
# which reads each `said:` line). /w holds `old`, the last release's
# packaging/arch as its release recorded it; `new`, this checkout's; `svrngs`,
# this build's program; `key.asc`, the release key.
#
# Each step's README: the last release's, `makepkg -si`, then `systemctl
# --user enable --now svrngs give`; this one's Update, "build and install
# the same way, then run `svrngs restart`". Its pacman answers by its own
# defaults (`--noconfirm`), as an update with no step more takes it; where
# it asks a question that refuses that, what it asked is said, and the
# update is taken as a person answering yes to each.
set -euo pipefail
said() { printf 'said: %s=%s\n' "$1" "$2"; }
unjudged() {
    said never-ran "$1"
    exit 0
}
# As b, in the folder the caller is in.
as_b() {
    runuser -u b -- env HOME=/home/b XDG_RUNTIME_DIR=/run/user/1000 \
        DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "$@"
}
# Up to two minutes, the tests' hang guard, for `what` to hold.
until_() {
    what=$1
    shift
    for _ in $(seq 240); do
        "$@" >/dev/null 2>&1 && return 0
        sleep 0.5
    done
    echo "arch-update: $what did not hold in 120 s" >&2
    return 1
}
group() { as_b svrngs ask /v1/groups | grep -o '"id":"[^"]*"' | head -1; }

cd /
pacman-key --init >/dev/null 2>&1
pacman-key --populate archlinux >/dev/null 2>&1
pacman -Syu --noconfirm --needed sudo fakeroot >/dev/null ||
    unjudged "pacman could not reach its mirrors from the container"
useradd -m -u 1000 b
echo 'b ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/b
cp -R /w/old /w/new /home/b/
chown -R b /home/b
loginctl enable-linger b
until_ "b's user manager" test -S /run/user/1000/bus
as_b gpg -q --import /w/key.asc 2>/dev/null

# The last release, as its README installs it.
(cd /home/b/old && as_b makepkg -si --noconfirm >/tmp/old.log 2>&1) || {
    tail -20 /tmp/old.log >&2
    unjudged "the last release's packages were not built from its signed download"
}
as_b systemctl --user enable --now svrngs give
until_ "the last release's svrngs answers" as_b svrngs ask /v1/groups
as_b svrngs new house --as Sam >/dev/null
said version_before "$(as_b svrngs version | head -1)"
said group_before "$(group)"
said identity_before "$(sha256sum /home/b/.svrngs/identity | cut -d' ' -f1)"

# This build's package: this checkout's packaging/arch whole, its source
# this build's svrngs in place of the release's signed download, and its
# sums those of what is here (makepkg -g).
cd /home/b/new
version=$(. ./PKGBUILD && echo "$pkgver")
tar -czf "svrngs-$version-linux-x86_64.tar.gz" -C /w svrngs
cat >>PKGBUILD <<'EOF'
# The test's: this build's svrngs from the checkout, one release past the last.
pkgrel=$((pkgrel + 1))
arch=(x86_64)
validpgpkeys=()
source_x86_64=("svrngs-$pkgver-linux-x86_64.tar.gz")
source_aarch64=()
EOF
chown -R b /home/b/new
as_b makepkg -g >>PKGBUILD
cd /

# The README's Update: built and installed the same way.
if (cd /home/b/new && as_b makepkg -si --noconfirm >/tmp/new.log 2>&1); then
    said asked none
else
    said asked "$(grep -o '::.*?' /tmp/new.log | head -1)"
    (cd /home/b/new && { yes || true; } | as_b makepkg -si >/tmp/new.log 2>&1) || {
        tail -20 /tmp/new.log >&2
        exit 1
    }
fi
said running_after_update "$(as_b systemctl --user is-active svrngs || true)"
said give_files "$(pacman -Qlq svrngs-give-bin 2>/dev/null | grep -v '/$' | tr '\n' ' ')"
said left "$(ls /usr/bin/give /usr/bin/svrngs-keeper /usr/lib/systemd/user/give.service 2>/dev/null | tr '\n' ' ')"

# Then `svrngs restart`, as the package says after an update.
as_b svrngs restart >/dev/null
until_ "this build's svrngs answers" as_b svrngs ask /v1/groups
said running "$(as_b systemctl --user is-active svrngs || true)"
said enabled "$(as_b systemctl --user is-enabled svrngs || true)"
said version_after "$(as_b svrngs version | head -1)"
said group_after "$(group)"
said identity_after "$(sha256sum /home/b/.svrngs/identity | cut -d' ' -f1)"
# Give's own program is taken up at svrngs's first round for its groups,
# after it answers (custody/run.rs `take_up`): its login link goes then.
dangling() { find /home/b/.config/systemd/user -xtype l 2>/dev/null | tr '\n' ' '; }
none_dangling() { [ -z "$(dangling)" ]; }
until_ "Give's login link taken away" none_dangling || true
said dangling "$(dangling)"

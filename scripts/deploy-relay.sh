#!/usr/bin/env bash
# deploy-relay.sh — put svrngs's own relay on a box the operator ordered by
# hand (svrn-docs rings/current/RELAY_COMMONS.md design 1: OVH VPS-2 if its
# order confirms a US location and no fair-use limit, else Hetzner US), and
# put each release on it again, so the relay is the build its clients are:
# scripts/release.sh publish runs it for the tag it signed, before the page.
# The box is ordered by hand with IPv4 and IPv6 and a firewall
# letting in TCP 80 and 443 and UDP 7842 (crates/svrngs/src/relay.rs). Over
# SSH, as root: svrngs by install.sh as the user svrngs,
# the unit install.sh prints with its file descriptors raised (a viral
# moment is ~50,000 phones holding a dial, RELAY_COMMONS design 1, and a
# systemd unit's default is 1,024), journald capped (a full disk was part of
# n0's 2024 outage), ssh by key alone, and the OS updating itself. Then the
# name's A and AAAA at Vercel, and a wait until the relay answers — its
# certificate asked by the relay once the name leads there. "Answers" has
# one home, scripts/relay-answers.sh.
#
#   scripts/deploy-relay.sh [--tag vX.Y.Z] [--host root@<address>]
#     [--name relay.svrnme.sh] [--scope svrnmesh] [--check] [--dry-run]
#
# What it puts there is the tag's GitHub release, built nowhere here: its
# svrngs-linux-<arch>.tar.gz and install.sh, their SHA256SUMS checked
# against the release key the tag holds (svrngs-release-key.asc), as
# release.sh signed() checks it. --tag defaults to the latest release.
# --host defaults to root at the address the name leads to; the first
# deploy, before the name has a record, names it.
#
# --check deploys nothing: it exits 0 when the box's relay is running the
# tag and answers, else 1, saying which. --dry-run fetches and checks the
# release, then prints every other step and runs none, ssh included.
# Needs ssh, scp, dig, gh, gpg, and the vercel CLI logged in to the scope.
set -euo pipefail
HOST="" NAME="" SCOPE=svrnmesh DRY="" TAG="" CHECK=""
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) TAG="${2:?--tag wants a release, vX.Y.Z}"; shift 2 ;;
    --check) CHECK=yes; shift ;;
    --host) HOST="${2:?--host wants user@address}"; shift 2 ;;
    --name) NAME="${2:?--name wants a name}"; shift 2 ;;
    --scope) SCOPE="${2:?--scope wants a team}"; shift 2 ;;
    --dry-run) DRY=yes; shift ;;
    *) echo "deploy-relay: unknown argument $1" >&2; exit 2 ;;
  esac
done
cd "$(dirname "$0")/.."
[ -n "$NAME" ] || NAME="$(sed -n 's|^pub const DEFAULT_RELAY: &str = "https://\(.*\)/";$|\1|p' crates/svrngs/src/cli.rs)"
[ -n "$NAME" ] || { echo "deploy-relay: cannot read DEFAULT_RELAY (crates/svrngs/src/cli.rs), and --name was not given" >&2; exit 1; }
say() { printf 'deploy-relay: %s\n' "$*"; }
stop() { echo "deploy-relay: $*" >&2; exit 1; }
run() { if [ -n "$DRY" ]; then say "would run: $*"; else "$@"; fi }
# By the address, as known_hosts holds the box (ssh root@relay.svrnme.sh asks its key again).
[ -n "$HOST" ] || HOST="root@$(dig +short A "$NAME" | tail -1)"
[ "$HOST" != root@ ] || stop "$NAME leads nowhere yet: give the box ordered by hand, --host root@<address> (RELAY_COMMONS design 1)"
[ -n "$TAG" ] || TAG="$(gh release view --json tagName --jq .tagName)" || stop "gh did not say the latest release: give it, --tag vX.Y.Z"
# The unit's own svrngs, said only while the unit runs, so a stopped relay is never taken for the tag.
running() {
  ssh -o ConnectTimeout=10 "$HOST" 'b=$(sed -n "s/^ExecStart=\([^ ]*\).*/\1/p" /etc/systemd/system/svrngs-relay.service) && systemctl is-active -q svrngs-relay && "$b" --version'
}
# What release.sh asks of the box before its page, and a deploy of itself last: the tag running, and answering.
check() {
  local now
  now="$(running)" || stop "$HOST is not running svrngs-relay (systemctl status svrngs-relay there says why)"
  case "$now" in "svrngs ${TAG#v} "*) ;; *) stop "$HOST runs ${now:-no svrngs it could name}, not $TAG" ;; esac
  scripts/relay-answers.sh "https://$NAME/" || stop "$HOST runs $TAG, but https://$NAME/ does not answer"
  say "$HOST runs $TAG ($now), and https://$NAME/ answers"
}
[ -z "$CHECK" ] || { check; exit 0; }
SITE="$(mktemp -d)/site" BOX="$(mktemp)"
trap 'rm -rf "${SITE%/site}" "$BOX"' EXIT
# The steps on the box, one ssh run; sh, as the box has it. It prints its
# IPv4 and IPv6 last, for the name's records below.
cat >"$BOX" <<'ON_BOX'
set -eu
id svrngs >/dev/null 2>&1 || useradd --create-home svrngs
chmod -R a+rX /tmp/site
(cd /tmp/site/get && sha256sum -c SHA256SUMS)
su - svrngs -c "sh /tmp/site/get/install.sh --archive /tmp/site/get/svrngs-linux-*.tar.gz https://$NAME/ --relay $NAME --open" |
  sed -n '/^\[Unit\]/,$p' >/etc/systemd/system/svrngs-relay.service
grep -q '^ExecStart=' /etc/systemd/system/svrngs-relay.service || { echo "install.sh printed no unit" >&2; exit 1; }
sed -i '/^\[Service\]$/a LimitNOFILE=65536' /etc/systemd/system/svrngs-relay.service
systemctl daemon-reload
systemctl enable svrngs-relay >/dev/null
systemctl restart svrngs-relay
mkdir -p /etc/systemd/journald.conf.d
printf '[Journal]\nSystemMaxUse=200M\n' >/etc/systemd/journald.conf.d/10-svrngs.conf
systemctl restart systemd-journald
mkdir -p /etc/ssh/sshd_config.d
printf 'PasswordAuthentication no\nKbdInteractiveAuthentication no\nPermitRootLogin prohibit-password\n' >/etc/ssh/sshd_config.d/10-svrngs.conf
sshd -t
systemctl reload ssh 2>/dev/null || systemctl reload sshd
if command -v apt-get >/dev/null 2>&1; then
  DEBIAN_FRONTEND=noninteractive apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq unattended-upgrades
  printf 'APT::Periodic::Update-Package-Lists "1";\nAPT::Periodic::Unattended-Upgrade "1";\n' >/etc/apt/apt.conf.d/20auto-upgrades
  systemctl enable --now unattended-upgrades
elif command -v dnf >/dev/null 2>&1; then
  dnf install -y -q dnf-automatic
  sed -i 's/^apply_updates *= *no/apply_updates = yes/' /etc/dnf/automatic.conf
  systemctl enable --now dnf-automatic.timer
else
  echo "this box runs neither apt nor dnf: turn its own updates on, then run this again" >&2
  exit 1
fi
echo "ADDRESS4=$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p')"
# An IPv6 the box holds but cannot reach out from would fail Let's Encrypt,
# which asks over IPv6 first: it is said only when a ping out answers.
if ping -6 -c1 -W3 2606:4700:4700::1111 >/dev/null 2>&1; then
  echo "ADDRESS6=$(ip -6 route get 2606:4700:4700::1111 2>/dev/null | sed -n 's/.* src \([0-9a-f:]*\).*/\1/p')"
fi
ON_BOX
say "checking $HOST answers over ssh"
run ssh -o ConnectTimeout=10 "$HOST" true
# The box's own platform alone, as install.sh names it.
PLATFORM=linux-x86_64
[ -n "$DRY" ] || PLATFORM="linux-$(ssh "$HOST" uname -m | sed 's/^arm64$/aarch64/')"
say "fetching $TAG's svrngs-$PLATFORM.tar.gz from its GitHub release"
mkdir -p "$SITE/get" "$SITE/keys"
chmod 700 "$SITE/keys"
gh release download "$TAG" --dir "$SITE/get" --pattern "svrngs-$PLATFORM.tar.gz" --pattern install.sh \
  --pattern SHA256SUMS --pattern SHA256SUMS.sig || stop "$TAG's release did not give svrngs-$PLATFORM.tar.gz, install.sh and its signed sums"
git show "$TAG:svrngs-release-key.asc" | gpg --homedir "$SITE/keys" --batch --quiet --import 2>/dev/null ||
  stop "$TAG is not a tag here holding svrngs-release-key.asc: git fetch --tags, then run this again"
gpg --homedir "$SITE/keys" --batch --verify "$SITE/get/SHA256SUMS.sig" "$SITE/get/SHA256SUMS" 2>/dev/null ||
  stop "$TAG's SHA256SUMS is not signed by the release key the tag holds, so nothing went to $HOST"
# The sums of what goes alone, so the box checks every file it is given and only those.
grep -E " \*?(svrngs-$PLATFORM\.tar\.gz|install\.sh)\$" "$SITE/get/SHA256SUMS" >"$SITE/get/SUMS"
[ "$(wc -l <"$SITE/get/SUMS")" -eq 2 ] || stop "$TAG's SHA256SUMS does not list both svrngs-$PLATFORM.tar.gz and install.sh"
mv "$SITE/get/SUMS" "$SITE/get/SHA256SUMS"
rm -rf "$SITE/keys" "$SITE/get/SHA256SUMS.sig"
run ssh "$HOST" 'rm -rf /tmp/site'
run scp -rq "$SITE" "$HOST:/tmp/site"
if [ -n "$DRY" ]; then
  say "would run on $HOST, as root:"
  sed 's/^/  /' "$BOX"
  IP4=203.0.113.7 IP6=2001:db8::7 # the dry-run's stand-ins; the box's own are read from it
else
  # shellcheck disable=SC2029 # NAME is the box's own name: expanding it here is the point
  out="$(ssh "$HOST" "NAME=$NAME sh -s" <"$BOX")"
  printf '%s\n' "$out"
  IP4="$(printf '%s\n' "$out" | sed -n 's/^ADDRESS4=//p')" IP6="$(printf '%s\n' "$out" | sed -n 's/^ADDRESS6=//p')"
  [ -n "$IP4" ] || { echo "deploy-relay: $HOST did not say its IPv4 (ip route get); its records cannot be made" >&2; exit 1; }
  [ -n "$IP6" ] || say "$HOST cannot reach out over IPv6, so the name gets no AAAA; run this again once it can"
fi
add() { # add <A|AAAA> <address> — the name's record at Vercel, once
  if [ -n "$DRY" ] || [ "$(dig +short "$1" "$NAME" @ns1.vercel-dns.com 2>/dev/null)" != "$2" ]; then
    run vercel dns add "${NAME#*.}" "${NAME%%.*}" "$1" "$2" --scope "$SCOPE"
  else
    say "$NAME already has its $1 record ($2)"
  fi
}
add A "$IP4"
[ -z "$IP6" ] || add AAAA "$IP6"
say "waiting for https://$NAME/ to answer — the name, then its certificate"
if [ -n "$DRY" ]; then
  say "would wait: scripts/relay-answers.sh https://$NAME/ until it answers"
else
  tries=0
  until scripts/relay-answers.sh "https://$NAME/" 2>/dev/null; do
    tries=$((tries + 1))
    [ "$tries" -lt 120 ] || { echo "deploy-relay: https://$NAME/ does not answer after 30 minutes; its records and journalctl -u svrngs-relay on the box say why" >&2; exit 1; }
    sleep 15
  done
  check
fi

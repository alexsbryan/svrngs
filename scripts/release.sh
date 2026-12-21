#!/usr/bin/env bash
# release.sh — release svrngs in two commands, typed as they are in the
# main checkout:
#
#   scripts/release.sh build      builds the release, publishing nothing
#   scripts/release.sh publish    signs it with the release key's passphrase, then has GitHub put it out
#
# publish signs and tags, pushes the tag, makes the GitHub release, and
# starts .github/workflows/deploy.yml, which runs `release.sh deploy` on
# what was signed, so the credentials to the relay, Vercel and
# svrngs-omarchy are GitHub's alone. deploy does the rest in order: it
# checks the signature, puts the release on
# svrngs's relay (scripts/deploy-relay.sh, skipped when the relay runs it
# already), publishes the page, reads the page back, writes the Arch package and pushes it to main
# (scripts/arch-package.py), then svrngs-omarchy's copy of it, beside this
# checkout (its packaging/arch/bump), pushed, then close canon's areas whose
# work has ended, work.<branch> and release.<tag>, pushed to main
# (scripts/canon_close.py). Each of the two skips a step already done, so
# one that stopped is run again as it is.
#
# Before them, in this order (DESIGN §7): the release's RELEASES.md section
# and the commit that sets its version, which also holds the app contract
# frozen as its number where it changed (scripts/contract.py --freeze, which
# build checks); that commit pushed; then the whole
# scripts/check.sh and the canonical group gate on it on a Mac and in
# Linux's gate image, each noting its verdict on the commit; then build,
# which refuses a commit whose notes lack a pass from both systems.
#
# What it publishes is the page where a group's link opens it: the page at
# https://<host>/ and every app at https://<label>.<host>/ (DESIGN §7), the
# same files at the root of every name under the host, so the host needs no
# rewrite. Ours (the operator, 2026-10-06) is the Vercel project
# svrngs-page, its domains group.svrnme.sh and *.group.svrnme.sh, apart from
# the svrnme.sh landing site. Beside the page, what a computer downloads
# from it (scripts/build-release.sh; DESIGN §7): at once for a build that
# meets its groups at n0's relays, and for one at svrngs's only once that
# relay answers (scripts/relay-answers.sh) — the switch, `SHIPPED` in the
# release commit's crates/svrngs/src/cli.rs, read by publish. Needs
# the vercel CLI, logged in to the scope, gpg, gh, curl, podman (for
# arch-package.py), canon (for canon_close.py) and ssh as root to the relay's
# box (deploy-relay.sh) where deploy runs, and build-release.sh's toolchain where build does.
#
# build builds the commit that set Cargo.toml's version, the release's
# prepare commit, though main has moved on (9be0fcc7 for V1.13.2, with main
# past it, on 2026-11-21); `build <commit>` builds another. The tag is that
# commit's own version. It builds only a commit whose code passed a whole
# check on macOS and on Linux, no step left unjudged by both, by every
# refs/notes/checks* ref's notes, GitHub's fetched first (`verdicts.py
# judge`): the notes on it, or on a commit that differs by its release notes,
# version and frozen contract alone. It checks the commit out in one worktree kept from
# release to release, ../svrngs-release beside this checkout, so cargo's
# release targets stay warm. A tree with changes of its own is refused, so
# a build is only its commit's. Then web/node_modules from the lock (npm
# ci) and no target/debug, the 8 GB a check there leaves (the operator's 15
# GB disk floor), and that commit's own build-web.sh and build-release.sh,
# under the Mac's one gate lock, since four release targets are a heavy run
# (/tmp/svrngs-gate.lock, as check.sh takes it). It writes the site, its
# log and the state publish reads under the worktree's target/, not a
# temporary folder, which macOS empties. The builds' output goes to stderr
# and the log, so stdout is only the next command.
#
# Every release carries Windows, which GitHub builds
# (.github/workflows/windows-release.yml). build takes that workflow's run
# that built the commit and passed, or one still running; with neither it
# starts one, which builds main's head, so it refuses a commit that is not
# main's head on origin. The run builds while the Mac and Linux downloads
# do, and build waits for it before the page, its progress shown; a failed
# run stops the release, naming the run's page. SVRNGS_WINDOWS_RUN=<id>
# names the run instead.
#
# A page is published only with its release's signature beside its sums,
# since every svrngs updates only from sums the release key signed (DESIGN
# §7, "A computer updates only from a signed release"). publish refuses
# a commit not on origin/main, since its tag must name what everyone can
# fetch, and signs only once: a tag that exists is taken as signed only for
# this build's commit with its sums' signature good, else refused. It gives
# each download, SHA256SUMS and install.sh a detached OpenPGP signature
# (`<file>.sig`, what a PKGBUILD's validpgpkeys checks), gives SHA256SUMS an
# SSH signature by the same key too (`SHA256SUMS.sshsig`, what install.sh
# checks with ssh-keygen where a system ships no gpg), signs the tag, and
# keeps the release on GitHub with the signatures and the public key. First
# it shows what changed in the interface since the last tag
# (scripts/interface_check.py --page), to read before the passphrase. The
# operator runs publish and types the release key's passphrase in gpg's dialog;
# no agent signs (RELEASES.md, "Signed releases"). The notes are
# RELEASES.md's section for the version, as the tagged commit has it.
set -euo pipefail
cd "$(dirname "$0")/.."
WORK="$(dirname "$PWD")/svrngs-release"
STATE="$WORK/target/release.state"
# Where the page is served, as web/install.sh fetches it.
PAGE=https://group.svrnme.sh
say() { echo "release: $*" >&2; }
stop() { say "$*"; exit 1; }
version() { git show "$1:Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p' | head -1; }
# Where the commit's computers meet their groups, the switch (PLAN §2): at
# n0's relays, chosen until the operator flips it; at svrngs's, whose relay
# answers before the build is signed for the GitHub release or published
# (DESIGN §7), so publish asks; unread, refused.
meets() {
  case "$(git show "$COMMIT:crates/svrngs/src/cli.rs" | sed -n 's/^pub const SHIPPED: MeetAt = MeetAt::\(.*\);$/\1/p')" in
    N0) say "$TAG meets its groups at n0's relays, until the switch to svrngs's (PLAN §2)" ;;
    Svrngs) RELAY="$(git show "$COMMIT:crates/svrngs/src/cli.rs" | sed -n 's/^pub const DEFAULT_RELAY: &str = "\(.*\)";$/\1/p')"
      scripts/relay-answers.sh "$RELAY" || stop "${RELAY:-no relay} does not answer, and $TAG meets its groups there: run scripts/deploy-relay.sh first" ;;
    *) stop "cannot read where $TAG meets its groups (SHIPPED, crates/svrngs/src/cli.rs at ${COMMIT:0:8})" ;;
  esac
}

# RUN, COMMIT's Windows build: SVRNGS_WINDOWS_RUN, else a run that passed or is running,
# else one started, which builds main's head, so only for it.
windows_run() {
  RUN=${SVRNGS_WINDOWS_RUN:-$(runs)} || unlisted
  [ -z "$RUN" ] || return 0
  [ "$(git ls-remote origin refs/heads/main | cut -f1)" = "$COMMIT" ] ||
    stop "no Windows build of ${COMMIT:0:8} passed or is running, and windows-release builds only main's head on origin, which ${COMMIT:0:8} is not, so nothing was built. Build a release while its commit is main's head, else set the next version"
  gh workflow run windows-release.yml --ref main >&2 || stop "GitHub did not start windows-release, as above, so nothing was built"
  say "started windows-release for ${COMMIT:0:8}; waiting for GitHub to list it"
  for _ in {1..40}; do sleep 3; RUN=$(runs) || unlisted; [ -z "$RUN" ] || return 0; done
  stop "GitHub has not listed the windows-release run started 2 minutes ago, so nothing was built. Find its id at https://github.com/alexsbryan/svrngs/actions/workflows/windows-release.yml, then SVRNGS_WINDOWS_RUN=<id> scripts/release.sh build"
}
# A windows-release run of COMMIT that passed, else one still running; none, nothing.
runs() {
  gh run list --workflow windows-release.yml --branch main --event workflow_dispatch --commit "$COMMIT" --json databaseId,headSha,status,conclusion \
      --jq '.[] | "\(.databaseId) \(.headSha) \(.status) \(.conclusion)"' |
    awk -v c="$COMMIT" '$2 != c { next } $4 == "success" && won == "" { won = $1 } $3 != "completed" && busy == "" { busy = $1 } END { print (won != "" ? won : busy) }'
}
unlisted() { stop "GitHub did not list windows-release's runs, so whether ${COMMIT:0:8} has a Windows build is unknown, and nothing was built. Check gh auth status, then build again"; }

# Waits for RUN, packs its build into $1/get for self-update and pins its download in
# $1/setup.json for the page; sign() signs both.
windows() {
  local out="$1/get" url="https://github.com/alexsbryan/svrngs/actions/runs/$RUN" exe=svrngs-windows-x86_64.exe archive=svrngs-windows-x86_64.tar.gz
  say "waiting for the Windows build of ${COMMIT:0:8}, $url"
  # Progress only: what the run's state reads next decides.
  gh run watch "$RUN" --interval 15 >&2 || true
  [ "$(gh api "repos/{owner}/{repo}/actions/runs/$RUN" --jq '[.path,.head_branch,.event,.conclusion,.head_sha]|join(" ")')" \
      = ".github/workflows/windows-release.yml main workflow_dispatch success $COMMIT" ] ||
    stop "Windows build $RUN did not succeed on main for this release commit, and every release carries Windows, so $TAG was not finished. $url says why; scripts/release.sh build again starts another"
  gh run download "$RUN" --name windows-x86_64 --dir "$out"
  tar -czf "$out/$archive" -C "$out" svrngs.exe
  mv "$out/svrngs.exe" "$out/$exe"
  # The installer on one line, its comments dropped, given the download and both files' sums.
  local script sums
  script=$(sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e '/^#/d' web/install-windows.ps1 | paste -sd ' ' -)
  sums=($(cd "$out" && shasum -a 256 "$exe" "$archive" | tee -a SHA256SUMS | cut -d' ' -f1))
  python3 -c 'import json, sys; print(json.dumps(sys.argv[1]), end="")' >"$1/setup.json" \
    "& { $script } 'https://github.com/alexsbryan/svrngs/releases/download/$TAG/$exe' '${sums[0]}' '${sums[1]}'"
}

# A heavy run, under the Mac's one gate lock, as check.sh takes it.
heavy() { lockf -k /tmp/svrngs-gate.lock "$@"; }
unbuilt() { stop "$TAG did not build, so there is nothing to sign. Its log, $LOG, says what failed; fix that, then scripts/release.sh build again"; }

build() {
  COMMIT="$(git rev-parse --quiet --verify "${1:-$(git log -1 --format=%H -G"^version = \"$(version HEAD)\"\$" -- Cargo.toml)}^{commit}")" \
    || stop "${1:-the commit that set version $(version HEAD)} is not a commit here, so nothing was built. Name one this checkout has: scripts/release.sh build <commit>"
  TAG="v$(version "$COMMIT")" SITE="$WORK/target/release-site" LOG="$WORK/target/release.log"
  local bins="$WORK/target/release-bins"
  # GitHub's own passes (passes.yml), beside this computer's.
  git fetch --quiet origin "+refs/notes/checks-github*:refs/notes/checks-github*" || stop "origin did not answer, so GitHub's passes are unknown and nothing was built. Check the network, then build again"
  python3 -I scripts/verdicts.py judge "$COMMIT" >&2 || stop "$TAG at ${COMMIT:0:8} has not passed the whole check and canonical group gate on both systems, as above, so nothing was built"
  # The app contract it ships is frozen as its number, so no number names two documents (svrn-docs INTERFACE.md
  # §15.2). The number is info.version, as `cargo xtask contract` writes it into CONTRACT.
  local contract
  contract="$(git show "$COMMIT:crates/svrngs-contract/src/generated.rs" | sed -n 's/^pub const CONTRACT: &str = "\(.*\)";$/\1/p')" || true
  git show "$COMMIT:contract/released/$contract.yaml" 2>/dev/null | cmp -s - <(git show "$COMMIT:contract/svrngs.yaml") \
    || stop "the app contract at ${COMMIT:0:8} says ${contract:-no number}, and contract/released/ freezes no such document, so nothing was built. Freeze it with contract.py --freeze, in scripts/, commit what it writes with the document, then scripts/release.sh build again"
  windows_run
  [ -e "$WORK" ] || git worktree add --quiet --detach "$WORK" "$COMMIT"
  [ -z "$(git -C "$WORK" status --porcelain)" ] || stop "$WORK, where releases are built, has changes of its own, so a build there would not be ${COMMIT:0:8}'s alone. See them with git -C $WORK status; keep what you need elsewhere, then git -C $WORK stash --include-untracked and build again"
  git -C "$WORK" checkout --quiet --detach "$COMMIT"
  rm -rf "$STATE" "$SITE" "$bins" "$WORK/target/debug"
  mkdir -p "$WORK/target"
  cd "$WORK"
  # A release is built only from what the size budget counts as shipping or
  # making it: each other file of scripts/ and apps/ leaves the tree first
  # (lean_check.py --unshipped), so a build that reaches one fails. They come
  # back as this ends. lean_check.py reads what ships from cargo's check of
  # it, whose build scripts take cr-sqlite's source and crates, so they are
  # here first, as build-release.sh fetches them.
  git submodule update --init --quiet && cargo fetch --quiet --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml \
    || stop "cr-sqlite's source or its crates did not fetch into $WORK, so nothing was built. Check the network, then scripts/release.sh build again"
  local unshipped
  unshipped="$(python3 -I scripts/lean_check.py --unshipped)" \
    || stop "${COMMIT:0:8}'s scripts/lean_check.py did not say which files of scripts/ and apps/ the release leaves out, so nothing was built"
  trap 'git -C "$WORK" checkout --quiet -- scripts apps' EXIT
  # Cargo loads every workspace member to build one, so a manifest stays and a Rust file is emptied, not removed.
  printf '%s\n' "$unshipped" | while IFS= read -r file; do case "$file" in ''|*/Cargo.toml) ;; *.rs) : >"$file" ;; *) rm -f -- "$file" ;; esac; done
  say "building $TAG from ${COMMIT:0:8} in $WORK, under the gate lock: if another heavy run holds it, this waits (lsof /tmp/svrngs-gate.lock names it)"
  # The downloads, the heavy part, first and apart (build-web.sh empties the
  # site), while GitHub builds Windows; then the page, which offers it.
  { npm ci --prefix web && heavy scripts/build-release.sh --out "$bins"; } 2>&1 | tee "$LOG" >&2 || unbuilt
  windows "$bins"
  SVRNGS_WINDOWS_RELEASE="$bins/setup.json" heavy scripts/build-web.sh --out "$SITE" 2>&1 | tee -a "$LOG" >&2 || unbuilt
  mv "$bins/get" "$SITE/get"
  # The phone's app as svrngs-mobile's android/sign.sh leaves it on this Mac, with android.json, the version it checks for.
  local android=${SVRNGS_ANDROID:-$(dirname "$PWD")/svrngs-mobile/android/out}
  if [ -s "$android/android.json" ]; then cp "$android/svrngs-android.apk" "$android/android.json" "$SITE/get/"; else say "no $android/android.json, so $TAG's page offers no Android app"; fi
  rm -r "$bins"
  cp web/vercel.json "$SITE/vercel.json"
  printf 'TAG=%q\nCOMMIT=%q\nSITE=%q\nLOG=%q\n' "$TAG" "$COMMIT" "$SITE" "$LOG" >"$STATE"
  say "$TAG is built from ${COMMIT:0:8} into $SITE, not published yet (its log: $LOG). Next, publish it, typing the release key's passphrase when gpg asks:"
  echo "  scripts/release.sh publish"
}

sign() {
  git fetch --quiet origin || stop "origin did not answer, so whether ${COMMIT:0:8} is pushed is unknown. Check the network, then scripts/release.sh publish again"
  git merge-base --is-ancestor "$COMMIT" origin/main || stop "${COMMIT:0:8} is not on origin/main, so $TAG would name a commit nobody else can fetch. Push it (git push origin main), then scripts/release.sh publish again"
  local title=V${TAG#v} get=$SITE/get key notes
  # awk reads RELEASES.md to its end: an early exit would end git show by
  # SIGPIPE, which pipefail counts as a failure.
  # A picture's path is the repository's; the release's notes name it at
  # the tag, where GitHub serves it (web/tests/releases.test.mjs).
  notes="$(git show "$COMMIT:RELEASES.md" | awk -v head="## $title," 'index($0, head) == 1 { on = 1; next } /^## / { on = 0 } on' | sed "s#](docs/#](https://github.com/alexsbryan/svrngs/raw/$TAG/docs/#g")"
  [ -n "$notes" ] || stop "RELEASES.md at ${COMMIT:0:8} has no section headed \"## $title,\", which is the release's notes. Add it, push it, then scripts/release.sh build again"
  # The release key at the commit, the one its signatures are checked against.
  key=$(git show "$COMMIT:svrngs-release-key.asc" | gpg --show-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }')
  # The page beside its downloads, so what CI publishes is what was signed here.
  [ -e "$get/SHA256SUMS.sig" ] || COPYFILE_DISABLE=1 tar --no-xattrs --exclude '*.tar.gz' --exclude '*.exe' -czf "$get/svrngs-page.tar.gz" -C "$SITE" .
  # Bind the installer, both archives and the starter pack to the same signed manifest.
  local downloads=("$get"/*.tar.gz "$get"/install.sh "$get"/svrngs-windows-x86_64.exe "$get"/pack.json)
  local signatures=("${downloads[@]/%/.sig}" "$get"/SHA256SUMS.sig)
  if git rev-parse --quiet --verify "refs/tags/$TAG" >/dev/null; then
    # A version is signed once: a tag that exists stands only for this build, signed.
    [ "$(git rev-parse "$TAG^{commit}")" = "$COMMIT" ] && signed || stop "$TAG is tagged already, but not as this build signed, and a version is signed once. To release again, set the next version in Cargo.toml and RELEASES.md, push it, then scripts/release.sh build"
    say "$TAG is signed already, as this build"
  else
    signs
  fi
  # By its full name, so a branch of the same name cannot stand in its way.
  git ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null || git push origin "refs/tags/$TAG"
  gh release view "$TAG" >/dev/null 2>&1 || gh release create "$TAG" --verify-tag --latest --title "$title" --notes "$notes

Signed by the svrngs release key, $key: each file has its \`.sig\`, and \`svrngs-release-key.asc\` is the key." \
    "${downloads[@]}" "${signatures[@]}" "$get"/SHA256SUMS "$get"/SHA256SUMS.sshsig \
    "$get"/svrngs-release-key.asc >&2
  say "$TAG is signed and released on GitHub (gh release download $TAG reads it back)"
}

# Signs what sign() named with the release key here, the interface since the last tag shown first.
signs() {
  local key get=$SITE/get
  # With no such key gpg exits 2, which pipefail would make a silent exit.
  key=$(gpg --list-secret-keys --with-colons "svrngs releases" | awk -F: '/^fpr/ { print $10; exit }') || true
  [ -n "$key" ] || stop "there is no 'svrngs releases' key here to sign with. Make it once: gpg --quick-generate-key 'svrngs releases' ed25519 sign 2y"
  # The interface's changes since the last tag and each commit's `Interface:`
  # line, read before signing.
  python3 scripts/interface_check.py --page "$COMMIT" >&2 || stop "the interface since the last release could not be read, so nothing was signed"
  # The same key signs the sums once more, as an SSH signature, which
  # install.sh checks with ssh-keygen on a system that ships no gpg (a
  # Mac). gpg's agent signs it, so the passphrase is typed in the same
  # dialog; whether the agent offers the key to ssh is asked before
  # anything is signed, since a release is signed whole or not at all.
  local home pub="$WORK/target/release-key.pub" grip
  home=$(gpgconf --list-dirs homedir) SSH_AUTH_SOCK=$(gpgconf --list-dirs agent-ssh-socket)
  export SSH_AUTH_SOCK
  gpg --export-ssh-key "$key!" >"$pub"
  grip=$(gpg --list-secret-keys --with-keygrip --with-colons "$key" | awk -F: '/^grp/ { print $10; exit }')
  ssh-add -L 2>/dev/null | grep -qF "$(cut -d' ' -f2 "$pub")" || stop "gpg's agent does not offer the release key to ssh-keygen, so nothing was signed. Once, type these three lines, then scripts/release.sh publish again:
  echo enable-ssh-support >>$home/gpg-agent.conf
  echo $grip >>$home/sshcontrol
  gpgconf --kill gpg-agent"
  say "$TAG ($COMMIT) by $key from $get"
  (cd "$get" && shasum -a 256 -c SHA256SUMS) >&2
  git show "$COMMIT:web/install.sh" >"$get/install.sh"
  (cd "$get" && shasum -a 256 -- "${downloads[@]##*/}" >SHA256SUMS)
  for file in "${downloads[@]}" "$get"/SHA256SUMS; do
    gpg --yes --local-user "$key" --detach-sign --output "$file.sig" "$file"
    gpg --verify "$file.sig" "$file"
  done
  ssh-keygen -Y sign -f "$pub" -n svrngs-release <"$get/SHA256SUMS" >"$get/SHA256SUMS.sshsig"
  ssh-keygen -Y verify -f <(echo "svrngs-release $(cat "$pub")") -I svrngs-release -n svrngs-release -s "$get/SHA256SUMS.sshsig" <"$get/SHA256SUMS" >&2
  gpg --armor --export "$key" >"$get/svrngs-release-key.asc"
  signed || stop "$key signed $TAG, but it is not the release key at ${COMMIT:0:8} (svrngs-release-key.asc), so nothing was tagged or published: every svrngs would refuse the update"
  git tag --sign --local-user "$key" --message "svrngs V${TAG#v}" "$TAG" "$COMMIT"
}

# Whether the site's sums are signed by the release key at the commit, checked by gpg in a keyring
# of its own that holds only that key, so no key this computer keeps counts, and are the files'.
signed() {
  local keyring="$WORK/target/release-keyring"
  rm -rf "$keyring" && mkdir -m 700 "$keyring"
  git show "$COMMIT:svrngs-release-key.asc" | gpg --homedir "$keyring" --batch --quiet --import 2>/dev/null
  gpg --homedir "$keyring" --batch --verify "$SITE/get/SHA256SUMS.sig" "$SITE/get/SHA256SUMS" 2>/dev/null &&
    (cd "$SITE/get" && shasum -a 256 -c SHA256SUMS) >&2
}

# The release on svrngs's relay before its page, so no computer the page updates meets an older relay.
relay() {
  scripts/deploy-relay.sh --tag "$TAG" --check >&2 && return
  scripts/deploy-relay.sh --tag "$TAG" >&2 || stop "$TAG is not on svrngs's relay, as above, so its page was not published. Fix that, then run the deploy workflow again"
}

page() {
  # What the Vercel CLI leaves in the site, its link and a token
  # (.env.local) among them, deleted however this ends.
  trap 'rm -rf "$SITE/.vercel" "$SITE/.env.local" "$SITE/.gitignore"' EXIT
  if served get/SHA256SUMS; then say "$TAG's page is published already"; else
    say "$TAG, its sums signed by the release key, to svrngs-page (svrnmesh)"
    vercel link ${VERCEL_TOKEN:+--token "$VERCEL_TOKEN"} --yes --project svrngs-page --scope svrnmesh --cwd "$SITE" >/dev/null
    vercel deploy ${VERCEL_TOKEN:+--token "$VERCEL_TOKEN"} --prod --yes --scope svrnmesh --cwd "$SITE"
  fi
  # Read back: what a computer fetches from the page is what was signed. arch-package.py reads GitHub's back.
  # Vercel serves the last release some seconds past its own "Ready" (deploy run 50865481223): up to 2 minutes.
  for file in get/SHA256SUMS get/SHA256SUMS.sig install.sh; do
    for _ in {1..24}; do ! served "$file" || break; sleep 5; done
    served "$file" || stop "$PAGE/$file is not what was signed, so the page is not this release. Run the deploy workflow again"
  done
  say "$TAG's page serves what was signed"
}

# Whether the page serves $1 as the signed site has it (install.sh, at the root, is get/'s).
served() { curl -fsS "$PAGE/$1" 2>/dev/null | cmp -s - "$SITE/get/${1#get/}"; }

# The Arch package from the signed release, on origin/main, then svrngs-omarchy's copy of it.
arch() {
  local version=${TAG#v} omarchy verdict
  omarchy="$(dirname "$PWD")/svrngs-omarchy"
  git fetch --quiet origin
  if git show origin/main:packaging/arch/PKGBUILD | grep -qx "pkgver=$version"; then
    say "packaging/arch is $version on origin/main already"
  else
    [ -z "$(git -C "$WORK" status --porcelain)" ] || stop "$WORK has changes of its own, so the Arch package was not written there. See them with git -C $WORK status, then run the deploy workflow again"
    git -C "$WORK" checkout --quiet --detach origin/main
    verdict="$(cd "$WORK" && python3 -I scripts/arch-package.py "$version" | tee >(cat >&2) | tail -1)" ||
      stop "the Arch package of $TAG did not verify, as above, so nothing was committed"
    git -C "$WORK" commit --quiet -m "$TAG: record the signed release and update the Arch package" \
      -m "scripts/release.sh deploy read the page back as signed; python3 -I scripts/arch-package.py $version: $verdict" -- packaging/arch/PKGBUILD
    git -C "$WORK" push --quiet origin HEAD:main || stop "main moved on origin while the Arch package was written. Run the deploy workflow again"
  fi
  [ -d "$omarchy/.git" ] || stop "there is no svrngs-omarchy at $omarchy, so Omarchy's package is not $version. Clone it there, then run the deploy workflow again"
  git -C "$omarchy" fetch --quiet origin
  if git -C "$omarchy" show origin/main:packaging/arch/svrngs-bin/PKGBUILD | grep -qx "pkgver=$version"; then
    say "svrngs-omarchy's svrngs-bin is $version on its origin already"
  else
    [ "$(git -C "$omarchy" rev-parse HEAD)" = "$(git -C "$omarchy" rev-parse origin/main)" ] && [ -z "$(git -C "$omarchy" status --porcelain -- packaging)" ] ||
      stop "$omarchy is not its origin/main as it is, so its copy was not made there. Push or set aside its work, then run the deploy workflow again"
    "$omarchy/packaging/arch/bump" "$version" "$PWD" origin/main >&2
    git -C "$omarchy" add packaging/arch/svrngs-bin
    git -C "$omarchy" commit --quiet -m "svrngs-bin $version, copied from svrngs $(git rev-parse --short=8 origin/main)"
    git -C "$omarchy" push --quiet origin HEAD:main
  fi
  say "$TAG is out: on GitHub, on its page, and in both Arch packages. git pull brings main's Arch commit here"
}

# Close canon's areas whose work ended, on origin/main. A rerun closes nothing new, so commits nothing.
close() {
  local judged=0
  git fetch --quiet origin
  [ -z "$(git -C "$WORK" status --porcelain)" ] || stop "$TAG is out, but $WORK has changes of its own, so canon's ended areas were not closed there. See them with git -C $WORK status, then run the deploy workflow again"
  git -C "$WORK" checkout --quiet --detach origin/main
  # Its lines to stderr, as every step's; a could-not-judge still pushes what did close.
  (cd "$WORK" && python3 -I scripts/canon_close.py --commit) >&2 || judged=$?
  if [ "$(git -C "$WORK" rev-parse HEAD)" != "$(git rev-parse origin/main)" ]; then
    git -C "$WORK" push --quiet origin HEAD:main || stop "$TAG is out, but main moved on origin while canon's areas were closed. Run the deploy workflow again"
  fi
  [ "$judged" = 0 ] || stop "$TAG is out, but canon's areas were not all judged or closed, as above. Check gh auth status and canon, then run the deploy workflow again"
  say "canon's areas whose work ended are closed on origin/main"
}

case "${1:-}" in
  build) [ $# -le 2 ] || stop "build takes one commit at most: scripts/release.sh build [<commit>]"; shift; build "$@" ;;
  # What build saved, TAG, COMMIT, SITE and LOG, as shell assignments.
  publish | deploy) [ $# -eq 1 ] || stop "$1 takes nothing after it: it reads what scripts/release.sh build saved"
    # Bash 3.2 can exit on a missing sourced file before running its fallback.
    [ -r "$STATE" ] || stop "there is no release built to publish: $STATE is missing or unreadable. Build it first: scripts/release.sh build"
    . "$STATE"
    meets; sign
    if [ "$1" = deploy ]; then relay; page; arch; close; else gh workflow run deploy.yml --ref main -f tag="$TAG" >&2; fi ;;
  *) say "svrngs is released in two steps, typed as they are:"
    sed -n 's/^#   \(scripts\/release\.sh .*\)$/  \1/p' "$0" >&2
    exit 2 ;;
esac

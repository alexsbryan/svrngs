// scripts/release.sh, its two steps typed with nothing after them (DESIGN
// §7): `build` builds the commit that set Cargo.toml's version, by that
// commit's own build scripts, in the worktree kept beside the checkout and
// under the gate lock, and saves what `publish` reads; `publish` signs only
// a commit on origin/main, once, then makes the GitHub release and starts the deploy workflow; `deploy`, that
// workflow's, puts the release on
// svrngs's relay, publishes the page and reads it back, makes both Arch packages, and closes canon's ended areas, skipping each
// step already done, so one that stopped is run again as it is.
//
// Each test makes a repository of its own, svrngs's files release.sh reads
// and two build scripts that say whose they are, with an origin of its own,
// and svrngs-omarchy beside it, its bump a stand-in. lockf, npm, cargo,
// curl, vercel and gh are stand-ins on PATH that keep what they were asked:
// vercel keeps the site it deploys, curl serves it back and gh keeps the
// release it makes and plays GitHub's Windows builds, so nothing is built,
// locked, fetched, published or asked of the internet. scripts/arch-package.py is a stand-in that writes
// the PKGBUILD's version, scripts/canon_close.py one that closes an area once, and scripts/deploy-relay.sh one that keeps what
// it was asked, its --check passing once the tag was deployed, and its
// deploy failing while relay.fails stands. On a host without shasum, the fixture supplies a
// sha256sum-backed copy for its release command. gpg is real, its home an
// empty folder, so no key this computer keeps can sign; the publishing tests make a throwaway key
// there.
//
// Each commit is noted as passing the whole check and canonical group gate
// on macOS and Linux, as scripts/verdicts.py notes them for build.
//
// Planted, each watched failing: the default commit taken as HEAD, or as the
// last to change Cargo.toml; the build scripts run from the checkout, not
// the release tree; the build run without the gate lock; target/debug kept;
// cr-sqlite's crates not fetched before the size budget's list;
// a commit with no whole check from macOS and Linux built, or one with a
// failed step, or a step neither could judge;
// the tree's own changes not refused; state that is missing not refused; a
// tag on another commit or a commit not on origin/main not refused; an
// argument after publish taken; a site signed by another key tagged; each
// step done again on a second publish; the page's read-back removed (a
// changed install.sh passed); svrngs-omarchy's own work not refused; the
// Vercel CLI's files left in the site; a release built without Windows, a
// failed Windows run taken, or one started for a commit not main's head;
// the page published before the relay deploy, the deploy done again when
// the relay runs the tag, or a page published after the deploy failed;
// a commit whose app contract is not frozen as its number built;
// an unshipped crate's manifest removed, or its code left whole;
// the page read back once, not waited for;
// publish deploying by itself, or not starting the workflow; the page left out of what is signed; deploy taking a
// release whose files are not what was signed.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';

const ROOT = new URL('../..', import.meta.url).pathname;
const READ = [
  'scripts/release.sh',
  'scripts/relay-answers.sh',
  'scripts/interface_check.py',
  'scripts/verdicts.py',
  'svrngs-release-key.asc',
  'crates/svrngs/src/cli.rs',
  'web/install.sh',
  'web/install-windows.ps1',
  'web/vercel.json',
];
const RELEASES =
  '# svrngs releases\n\n## V1.0.0, 1 January 2026\n\nThe first.\n\n## V0.9.0, 1 December 2025\n\nOlder.\n';
// What a stand-in does after it keeps its name and arguments, one line each.
const STANDS_IN = {
  lockf: 'shift 2\nexec "$@"',
  npm: '',
  sleep: '',
  cargo: '',
  // The page, as the vercel stand-in last deployed it, once curl.late's lines, one an ask, are used up: until then
  // the page before it. Any other address, a relay, answers.
  curl:
    'if [ -s "$0.late" ]; then case $* in *group.svrnme.sh*) sed -i.old 1d "$0.late"; echo before; exit ;; esac; fi\n' +
    'for a in "$@"; do url=$a; done\n' +
    'case $url in https://group.svrnme.sh/*) cat "${0%/*}/live/${url#https://group.svrnme.sh/}" ;; esac',
  // Each argument apart, since the notes are lines of their own; the sums
  // of the release made, which view reads. Windows runs are gh.runs's lines (id, commit, status, conclusion);
  // with none, each commit has one that passed, its id the commit. A run
  // started is gh.start's line, and watching it ends it as gh.ends says.
  gh: String.raw`case "$1 $2" in
"release view") [ -e "$0.sums" ] ;;
"run list") if [ -e "$0.runs" ]; then cat "$0.runs"; else git rev-list --all | sed 's/.*/& & completed success/'; fi ;;
"workflow run") [ "$3" != windows-release.yml ] || cat "$0.start" >>"$0.runs" ;;
"run watch") [ ! -e "$0.ends" ] || { sed "s/^$3 \([^ ]*\) .*/$3 \1 completed $(cat "$0.ends")/" "$0.runs" >"$0.next" && mv "$0.next" "$0.runs"; } ;;
"run download") printf 'Windows %s' "$3" >"$7/svrngs.exe" ;;
"api "*) run=$(basename "$2"); set -- $(if [ -e "$0.runs" ]; then grep "^$run " "$0.runs"; else echo "$run $run completed success"; fi)
  echo ".github/workflows/windows-release.yml main workflow_dispatch $4 $2" ;;
*) printf "%s\0" "$@" >"$0.args"
  for a in "$@"; do case $a in */SHA256SUMS) cp "$a" "$0.sums" ;; esac; done ;;
esac`,
  vercel:
    'for a in "$@"; do [ "$prev" = --cwd ] && cwd=$a; prev=$a; done\n' +
    '[ "$1" != link ] || { mkdir -p "$cwd/.vercel"; touch "$cwd/.env.local" "$cwd/.gitignore"; }\n' +
    '[ "$1" != deploy ] || { rm -rf "${0%/*}/live"; cp -R "$cwd" "${0%/*}/live"; }',
};

// A repository whose commit `prepare` sets version 1.0.0 and whose next,
// `after`, changes its build scripts and Cargo.toml but not the version,
// both pushed.
function fixture(t) {
  const at = realpathSync(mkdtempSync(join(tmpdir(), 'rel-')));
  t.after(() => {
    spawnSync('gpgconf', ['--kill', 'gpg-agent'], {
      env: { ...process.env, GNUPGHOME: join(at, 'gpg') },
    });
    rmSync(at, { recursive: true, force: true });
  });
  const repo = join(at, 'svrngs');
  const work = join(at, 'svrngs-release');
  const asked = join(at, 'asked');
  // Without git's own variables: a hook exports GIT_INDEX_FILE, the index
  // of the commit being made, which every git here would otherwise write.
  // Watched: under the pre-commit hook the fixture's `git add -A` rewrote
  // it, and the commit's own check found only the fixture's Cargo.toml.
  const env = {
    ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_'))),
    PATH: `${join(at, 'bin')}:${process.env.PATH}`,
    GNUPGHOME: join(at, 'gpg'),
  };
  const put = (path, text, mode = 0o644) => {
    mkdirSync(dirname(join(repo, path)), { recursive: true });
    writeFileSync(join(repo, path), text);
    chmodSync(join(repo, path), mode);
  };
  const git = (...args) => execFileSync('git', args, { cwd: repo, env, encoding: 'utf8' }).trim();
  const builds = (whose) => {
    put(
      'scripts/build-web.sh',
      '#!/bin/sh\n[ ! -e apps/example/app.js ] || { echo "an example app reached the build" >&2; exit 1; }\n' +
        '[ -s apps/example/Cargo.toml ] && [ -e apps/example/lib.rs ] && [ ! -s apps/example/lib.rs ] || { echo "cargo could not load the tree" >&2; exit 1; }\n' +
        `mkdir -p "$2"\necho ${whose} >"$2/index.html"\ncp web/install.sh "$2/install.sh"\n` +
        'if [ -n "$SVRNGS_WINDOWS_RELEASE" ]; then cp "$SVRNGS_WINDOWS_RELEASE" "$2/windows.json"; fi\n',
      0o755,
    );
    put(
      'scripts/build-release.sh',
      `#!/bin/sh\nmkdir -p "$2/get" && cd "$2/get"\necho ${whose} >svrngs-linux-x86_64.tar.gz\necho '{}' >pack.json\n` +
        'shasum -a 256 svrngs-linux-x86_64.tar.gz >SHA256SUMS\n',
      0o755,
    );
  };
  for (const f of READ) {
    mkdirSync(dirname(join(repo, f)), { recursive: true });
    copyFileSync(join(ROOT, f), join(repo, f));
  }
  put('.gitignore', 'target/\nnode_modules/\n');
  put('Cargo.toml', '[workspace.package]\nversion = "1.0.0"\n');
  put('RELEASES.md', RELEASES);
  // An example app, which never ships, and a stand-in of the size budget's
  // line naming it among what the release leaves out of the tree it builds.
  put('apps/example/app.js', 'an example\n');
  // A crate of it, whose manifest cargo loads with the workspace: that stays, its code emptied.
  put('apps/example/Cargo.toml', '[package]\nname = "example"\n');
  put('apps/example/lib.rs', 'pub fn example() {}\n');
  put('packaging/arch/PKGBUILD', 'pkgver=0.9.0\n');
  put(
    'scripts/arch-package.py',
    'import json, pathlib, sys\npathlib.Path("packaging/arch/PKGBUILD").write_text(f"pkgver={sys.argv[1]}\\n")\n' +
      'print(json.dumps({"state": "passed", "pkgver": sys.argv[1]}))\n',
  );
  // canon_close.py's stand-in: closes work.done once, committing the acts alone; canon.unjudged makes it could-not-judge.
  put('.canon/acts.jsonl', '');
  put(
    'scripts/canon_close.py',
    'import pathlib, subprocess, sys\n' +
      `open(${JSON.stringify(asked)}, "a").write("canon_close " + " ".join(sys.argv[1:]) + "\\n")\n` +
      `if pathlib.Path(${JSON.stringify(join(at, 'canon.unjudged'))}).exists():\n` +
      '    print("could-not-judge  work.x: gh failed"); sys.exit(1)\n' +
      'acts = pathlib.Path(".canon/acts.jsonl")\n' +
      'if "work.done" in acts.read_text(): sys.exit(0)\n' +
      'acts.write_text(acts.read_text() + "work.done\\n")\n' +
      'subprocess.run(["git", "commit", "-q", "-m", "canon: close work.done", "--", str(acts)], check=True)\n',
  );
  put(
    'scripts/deploy-relay.sh',
    `#!/bin/sh\necho "deploy-relay $*" >>"${asked}"\n` +
      `case "$*" in *--check*) [ -e "${at}/relay.$2" ] ;; *) [ ! -e "${at}/relay.fails" ] && touch "${at}/relay.$2" ;; esac\n`,
    0o755,
  );
  put(
    'scripts/lean_check.py',
    'import sys\nassert sys.argv[1:] == ["--unshipped"]\nprint("apps/example/Cargo.toml\\napps/example/app.js\\napps/example/lib.rs")\n',
  );
  // The app contract, frozen as its number, as scripts/contract.py --freeze leaves it.
  put('crates/svrngs-contract/src/generated.rs', 'pub const CONTRACT: &str = "1.0";\n');
  put('contract/svrngs.yaml', 'the contract\n');
  put('contract/released/1.0.yaml', 'the contract\n');
  builds('prepare');
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 'release@example.invalid');
  git('config', 'user.name', 'release test');
  git('add', '-A');
  git('commit', '-q', '-m', 'prepare V1.0.0');
  const prepare = git('rev-parse', 'HEAD');
  builds('after');
  put(
    'Cargo.toml',
    '[workspace.package]\nversion = "1.0.0"\n\n[workspace.dependencies]\nserde = "1"\n',
  );
  git('commit', '-q', '-am', 'a change after it');
  const after = git('rev-parse', 'HEAD');
  execFileSync('git', ['init', '-q', '--bare', join(at, 'origin.git')], { env });
  git('remote', 'add', 'origin', join(at, 'origin.git'));
  git('push', '-q', 'origin', 'main');
  // A whole check that passed on each system, noted on `commit`.
  const checked = (commit, ...lines) => {
    lines = lines.length
      ? lines
      : ['macOS mac', 'Linux box'].map((s) => `${s} 2026-12-04T00:00:00Z exit 0`);
    for (const line of lines) git('notes', '--ref', 'checks', 'append', '-m', line, commit);
  };
  const canonical = (commit, ...lines) => {
    lines = lines.length
      ? lines
      : ['macOS mac', 'Linux box'].map(
          (s) => `${s} 2026-12-04T00:00:00Z canonical passed fresh jump walk`,
        );
    for (const line of lines) git('notes', '--ref', 'checks', 'append', '-m', line, commit);
  };
  checked(prepare);
  checked(after);
  canonical(prepare);
  canonical(after);
  mkdirSync(join(at, 'bin'));
  if (spawnSync('shasum', ['-a', '256'], { input: '', env }).error?.code === 'ENOENT') {
    const shim = join(at, 'bin/shasum');
    writeFileSync(
      shim,
      '#!/bin/sh\n[ "$1" = -a ] && [ "$2" = 256 ] || exit 2\nshift 2\nexec sha256sum "$@"\n',
    );
    chmodSync(shim, 0o755);
  }
  mkdirSync(join(at, 'gpg'), { mode: 0o700 });
  for (const [name, body] of Object.entries(STANDS_IN)) {
    writeFileSync(join(at, 'bin', name), `#!/bin/sh\necho "${name} $*" >>"${asked}"\n${body}\n`);
    chmodSync(join(at, 'bin', name), 0o755);
  }
  // svrngs-omarchy beside the checkout, pushed, its bump writing the version
  // from the svrngs commit it is given.
  const omarchy = join(at, 'svrngs-omarchy');
  const og = (...args) =>
    execFileSync('git', ['-C', omarchy, ...args], { env, encoding: 'utf8' }).trim();
  mkdirSync(join(omarchy, 'packaging/arch/svrngs-bin'), { recursive: true });
  writeFileSync(join(omarchy, 'packaging/arch/svrngs-bin/PKGBUILD'), 'pkgver=0.9.0\n');
  const bump = join(omarchy, 'packaging/arch/bump');
  writeFileSync(
    bump,
    `#!/bin/sh\necho "bump $*" >>"${asked}"\ngit -C "$2" rev-parse --verify "$3" >/dev/null || exit 1\n` +
      'echo "pkgver=$1" >"${0%/*}/svrngs-bin/PKGBUILD"\n',
  );
  chmodSync(bump, 0o755);
  og('init', '-q', '-b', 'main');
  og('config', 'user.email', 'release@example.invalid');
  og('config', 'user.name', 'release test');
  og('add', '-A');
  og('commit', '-q', '-m', 'svrngs-bin 0.9.0');
  execFileSync('git', ['init', '-q', '--bare', join(at, 'omarchy.git')], { env });
  og('remote', 'add', 'origin', join(at, 'omarchy.git'));
  og('push', '-q', 'origin', 'main');
  return {
    at,
    repo,
    work,
    git,
    og,
    gpg: (...args) => execFileSync('gpg', args, { env, encoding: 'utf8' }),
    put,
    checked,
    canonical,
    prepare,
    after,
    env,
    site: join(work, 'target/release-site'),
    release(...args) {
      rmSync(asked, { force: true });
      const said = spawnSync(join(repo, 'scripts/release.sh'), args, { env, encoding: 'utf8' });
      const all = existsSync(asked) ? readFileSync(asked, 'utf8').trim().split('\n') : [];
      return { ...said, all, asked: (tool) => all.filter((l) => l.startsWith(`${tool} `)) };
    },
    state() {
      return readFileSync(join(work, 'target/release.state'), 'utf8');
    },
  };
}

test('build builds the commit that set the version, by its own scripts, in the kept tree under the gate lock', (t) => {
  const f = fixture(t);
  const built = f.release('build');
  assert.equal(built.status, 0, built.stderr);
  assert.equal(built.stdout, '  scripts/release.sh publish\n');
  assert.match(f.state(), new RegExp(`^TAG=v1\\.0\\.0\nCOMMIT=${f.prepare}\nSITE=${f.site}\n`));
  assert.equal(readFileSync(join(f.site, 'index.html'), 'utf8'), 'prepare\n');
  assert.ok(existsSync(join(f.site, 'vercel.json')));
  assert.equal(f.git('-C', f.work, 'rev-parse', 'HEAD'), f.prepare);
  // The example app was out of the tree while it built, and is back.
  assert.equal(readFileSync(join(f.work, 'apps/example/app.js'), 'utf8'), 'an example\n');
  assert.equal(f.git('-C', f.work, 'status', '--porcelain'), '');
  assert.deepEqual(built.asked('npm'), ['npm ci --prefix web']);
  // cr-sqlite's crates, which the size budget's check of what ships builds.
  assert.deepEqual(built.asked('cargo'), [
    'cargo fetch --quiet --manifest-path vendor/cr-sqlite/core/rs/bundle_static/Cargo.toml',
  ]);
  // The downloads first, then the page, each under the gate lock.
  assert.deepEqual(built.asked('lockf'), [
    `lockf -k /tmp/svrngs-gate.lock scripts/build-release.sh --out ${f.work}/target/release-bins`,
    `lockf -k /tmp/svrngs-gate.lock scripts/build-web.sh --out ${f.site}`,
  ]);
  assert.ok(!existsSync(join(f.work, 'target/release-bins')));

  // The same tree again, at the commit named, with no target/debug left.
  mkdirSync(join(f.work, 'target/debug'), { recursive: true });
  const again = f.release('build', f.after);
  assert.equal(again.status, 0, again.stderr);
  assert.match(f.state(), new RegExp(`COMMIT=${f.after}\n`));
  assert.equal(readFileSync(join(f.site, 'index.html'), 'utf8'), 'after\n');
  assert.ok(!existsSync(join(f.work, 'target/debug')));
});

test('build refuses a release tree with changes of its own, and builds nothing', (t) => {
  const f = fixture(t);
  assert.equal(f.release('build').status, 0);
  writeFileSync(join(f.work, 'stray.txt'), 'mine\n');
  const said = f.release('build', f.after);
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /has changes of its own/);
  assert.match(said.stderr, new RegExp(`git -C ${f.work} status`));
  assert.deepEqual(said.asked('lockf'), []);
  assert.equal(f.git('-C', f.work, 'rev-parse', 'HEAD'), f.prepare);
});

test('build refuses a commit whose app contract is not frozen as its number, and builds nothing', (t) => {
  const f = fixture(t);
  f.put('contract/svrngs.yaml', 'the contract, grown\n');
  f.git('commit', '-q', '-am', 'the contract grown, and still saying 1.0');
  const grown = f.git('rev-parse', 'HEAD');
  f.checked(grown);
  f.canonical(grown);
  const said = f.release('build', grown);
  assert.equal(said.status, 1, said.stderr);
  assert.match(
    said.stderr,
    /says 1\.0, and contract\/released\/ freezes no such document, so nothing was built/,
  );
  assert.deepEqual(said.asked('lockf'), []);
  assert.ok(!existsSync(f.work));
});

test('build refuses a commit with no passing whole check from macOS and from Linux, and builds nothing', (t) => {
  const f = fixture(t);
  const refused = (because) => {
    const said = f.release('build');
    assert.equal(said.status, 1, said.stderr);
    assert.match(said.stderr, because);
    assert.match(
      said.stderr,
      /has not passed the whole check and canonical group gate on both systems, as above, so nothing was built/,
    );
    assert.deepEqual(said.asked('lockf'), []);
    assert.ok(!existsSync(f.work));
  };
  f.git('notes', '--ref', 'checks', 'remove', f.prepare);
  refused(
    /no whole check from macOS that exited 0: run check\.sh in scripts\/, with no arguments, on a Mac/,
  );
  f.checked(f.prepare, 'macOS mac 2026-12-04T00:00:00Z exit 0; could-not-judge internet');
  refused(/no whole check from Linux that exited 0: run the gate image/);
  f.checked(f.prepare, 'Linux box 2026-12-04T00:00:00Z exit 1; failed browser');
  refused(/no whole check from Linux that exited 0/);
  f.checked(f.prepare, 'Linux box 2026-12-04T01:00:00Z exit 0; could-not-judge internet');
  refused(/could judge neither of internet/);
  // Fetched from the gate image's clone to a ref of its own.
  f.git(
    'notes',
    '--ref',
    'checks-box',
    'append',
    '-m',
    'Linux box 2026-12-04T02:00:00Z exit 0',
    f.prepare,
  );
  f.canonical(f.prepare);
  assert.equal(f.release('build').status, 0);
});

test('build refuses missing, partial and wrong-commit canonical evidence before building', (t) => {
  const f = fixture(t);
  const refused = () => {
    const said = f.release('build');
    assert.equal(said.status, 1, said.stderr);
    assert.match(
      said.stderr,
      /has not passed the whole check and canonical group gate on both systems/,
    );
    assert.deepEqual(said.asked('lockf'), []);
    assert.ok(!existsSync(f.work));
  };
  f.git('notes', '--ref', 'checks', 'remove', f.prepare);
  f.checked(f.prepare);
  refused();
  f.canonical(f.prepare, 'macOS mac 2026-12-04T00:00:00Z canonical passed fresh jump walk');
  f.canonical(f.prepare, 'Linux box 2026-12-04T00:00:00Z canonical passed fresh jump');
  refused();
  f.canonical(f.after, 'Linux box 2026-12-04T00:00:00Z canonical passed fresh jump walk');
  refused();
});

test('build takes the Windows run that built its commit, else starts one, and waits for it', (t) => {
  const f = fixture(t);
  const gh = join(f.at, 'bin/gh');
  // GitHub's windows-release runs, one line each: id, commit, status, conclusion.
  const runs = (...lines) => writeFileSync(`${gh}.runs`, lines.map((l) => `${l}\n`).join(''));
  const started = (line, ends) => {
    writeFileSync(`${gh}.start`, `${line}\n`);
    writeFileSync(`${gh}.ends`, ends);
  };
  const windows = (built, run) => {
    assert.equal(built.status, 0, built.stderr);
    assert.ok(built.asked('gh').includes(`gh run watch ${run} --interval 15`));
    const get = join(f.site, 'get');
    const exe = join(get, 'svrngs-windows-x86_64.exe');
    const archive = join(get, 'svrngs-windows-x86_64.tar.gz');
    assert.equal(readFileSync(exe, 'utf8'), `Windows ${run}`);
    assert.equal(
      execFileSync('tar', ['-xOf', archive, 'svrngs.exe'], { encoding: 'utf8' }),
      `Windows ${run}`,
    );
    const command = JSON.parse(readFileSync(join(f.site, 'windows.json'), 'utf8'));
    assert.match(command, /\/releases\/download\/v1\.0\.0\/svrngs-windows-x86_64\.exe/);
    for (const file of [exe, archive])
      assert.ok(
        command.includes(
          execFileSync('shasum', ['-a', '256', file], { env: f.env, encoding: 'utf8' }).split(
            ' ',
          )[0],
        ),
      );
    execFileSync('shasum', ['-a', '256', '-c', 'SHA256SUMS'], {
      cwd: get,
      env: f.env,
      stdio: 'ignore',
    });
    assert.ok(!existsSync(join(f.work, 'target/release-bins')));
  };
  const dispatched = (said) =>
    said.asked('gh').filter((l) => l === 'gh workflow run windows-release.yml --ref main');

  // Found: the run of this commit that passed, past a failed one and another commit's.
  runs(
    `71 ${f.prepare} completed failure`,
    `72 ${f.after} completed success`,
    `73 ${f.prepare} completed success`,
  );
  const found = f.release('build');
  windows(found, 73);
  assert.deepEqual(dispatched(found), []);

  // Named: a run of another commit is refused, and the release is not finished.
  f.env.SVRNGS_WINDOWS_RUN = '72';
  const named = f.release('build');
  delete f.env.SVRNGS_WINDOWS_RUN;
  assert.equal(named.status, 1, named.stderr);
  assert.match(named.stderr, /Windows build 72 did not succeed on main for this release commit/);
  assert.ok(!existsSync(join(f.work, 'target/release.state')));

  // None for a commit not main's head: none is started, since the workflow builds main's head.
  runs(`71 ${f.prepare} completed failure`);
  const behind = f.release('build');
  assert.equal(behind.status, 1, behind.stderr);
  assert.match(behind.stderr, /windows-release builds only main's head on origin/);
  assert.deepEqual(dispatched(behind), []);
  assert.deepEqual(behind.asked('lockf'), []);

  // Running: waited for, none started.
  runs(`76 ${f.after} in_progress `);
  writeFileSync(`${gh}.ends`, 'success');
  const running = f.release('build', f.after);
  windows(running, 76);
  assert.deepEqual(dispatched(running), []);

  // Started: main's head with no run that passed gets one, waited for.
  runs(`71 ${f.after} completed failure`);
  started(`74 ${f.after} queued`, 'success');
  const fresh = f.release('build', f.after);
  windows(fresh, 74);
  assert.equal(dispatched(fresh).length, 1);
  assert.match(fresh.stderr, /started windows-release for [0-9a-f]{8}/);

  // Started and failed: the release stops, naming the run's page.
  runs(`71 ${f.after} completed failure`);
  started(`75 ${f.after} queued`, 'failure');
  const failed = f.release('build', f.after);
  assert.equal(failed.status, 1, failed.stderr);
  assert.equal(dispatched(failed).length, 1);
  assert.match(failed.stderr, /Windows build 75 did not succeed on main for this release commit/);
  assert.match(failed.stderr, /github\.com\/alexsbryan\/svrngs\/actions\/runs\/75 says why/);
  assert.ok(!existsSync(join(f.work, 'target/release.state')));
});

test('publish refuses when nothing is built, and takes nothing after it', (t) => {
  const f = fixture(t);
  const said = f.release('publish');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /there is no release built to publish/);
  assert.match(said.stderr, /scripts\/release\.sh build/);
  const more = f.release('publish', 'v1.0.0', f.prepare, f.site);
  assert.equal(more.status, 1, more.stderr);
  assert.match(more.stderr, /takes nothing after it/);
  assert.deepEqual([...said.asked('gh'), ...said.asked('vercel')], []);
});

test('publish refuses a version tagged on another commit, or tagged and its site unsigned', (t) => {
  const f = fixture(t);
  assert.equal(f.release('build').status, 0);
  for (const at of [f.after, f.prepare]) {
    f.git('tag', '-f', 'v1.0.0', at);
    const said = f.release('publish');
    assert.equal(said.status, 1, said.stderr);
    assert.match(said.stderr, /v1\.0\.0 is tagged already, but not as this build signed/);
    assert.deepEqual([...said.asked('gh'), ...said.asked('vercel')], []);
    assert.ok(!existsSync(join(f.site, 'get/SHA256SUMS.sig')));
  }
});

test('publish refuses a commit not on origin/main, and tags nothing', (t) => {
  const f = fixture(t);
  f.put('Cargo.toml', '[workspace.package]\nversion = "1.0.1"\n');
  f.git('commit', '-q', '-am', 'prepare V1.0.1, not pushed');
  f.checked(f.git('rev-parse', 'HEAD'));
  f.canonical(f.git('rev-parse', 'HEAD'));
  assert.equal(f.release('build').status, 0);
  const said = f.release('publish');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /is not on origin\/main/);
  assert.match(said.stderr, /git push origin main/);
  assert.equal(f.git('tag', '-l'), '');
  assert.deepEqual(said.asked('gh'), []);
});

// The release key's own agent offering it to ssh-keygen, as the operator
// sets it once (release.sh's refusal says the lines): the key's keygrip in
// sshcontrol, ssh support on, the agent started again.
function offersToSsh(f) {
  const listed = f.gpg('--list-secret-keys', '--with-keygrip', '--with-colons', 'svrngs releases');
  const grip = listed.split('\n').find((line) => line.startsWith('grp:'));
  writeFileSync(join(f.env.GNUPGHOME, 'sshcontrol'), `${grip.split(':')[9]}\n`);
  writeFileSync(join(f.env.GNUPGHOME, 'gpg-agent.conf'), 'enable-ssh-support\n');
  spawnSync('gpgconf', ['--kill', 'gpg-agent'], { env: f.env });
}

// A throwaway release key in the fixture's gpg, offered to ssh-keygen if
// `ssh`. With `committed`, it is the commit's svrngs-release-key.asc, in a
// commit of its own, checked and pushed, which is built.
function keyed(f, { ssh = true, committed = true } = {}) {
  f.gpg(
    '--batch',
    '--passphrase',
    '',
    '--quick-generate-key',
    'svrngs releases',
    'ed25519',
    'sign',
    '1d',
  );
  if (ssh) offersToSsh(f);
  if (committed) {
    f.put('svrngs-release-key.asc', f.gpg('--armor', '--export', 'svrngs releases'));
    f.git('commit', '-q', '-am', 'the release key');
    f.git('push', '-q', 'origin', 'main');
  }
  f.checked(f.git('rev-parse', 'HEAD'));
  f.canonical(f.git('rev-parse', 'HEAD'));
  const built = f.release('build', f.git('rev-parse', 'HEAD'));
  assert.equal(built.status, 0, built.stderr);
}

test('publish signs, releases on GitHub and starts the deploy; deploy publishes the page and reads it back, then makes both Arch packages, each once', (t) => {
  const f = fixture(t);
  keyed(f, { ssh: false });
  const get = join(f.site, 'get');
  // An agent that does not offer the key to ssh-keygen: nothing is signed,
  // and the refusal gives the lines that set it, once.
  const unset = f.release('publish');
  assert.equal(unset.status, 1, unset.stderr);
  assert.match(unset.stderr, /does not offer the release key to ssh-keygen, so nothing was signed/);
  assert.match(unset.stderr, /echo [0-9A-F]{40} >>.*\/sshcontrol\n {2}gpgconf --kill gpg-agent/);
  assert.ok(!existsSync(join(get, 'SHA256SUMS.sig')), 'signed before the agent was asked');
  assert.equal(f.git('tag', '-l'), '');
  offersToSsh(f);

  const said = f.release('publish');
  assert.equal(said.status, 0, said.stderr);
  assert.equal(said.stdout.includes('scripts/release.sh'), false);
  // What changed in the interface, shown before the passphrase.
  assert.match(said.stderr, /The interface since the first commit, to [0-9a-f]{40}/);
  // The sums' SSH signature, by the same key, as install.sh checks it with
  // ssh-keygen; sums changed after are refused by it.
  const listed = f.gpg('--list-keys', '--with-colons', 'svrngs releases');
  const fingerprint = listed
    .split('\n')
    .find((line) => line.startsWith('fpr:'))
    .split(':')[9];
  const pub = execFileSync('gpg', ['--export-ssh-key', `${fingerprint}!`], { env: f.env });
  writeFileSync(join(f.at, 'signers'), `svrngs-release ${pub}`);
  const verify = ['-Y', 'verify', '-f', join(f.at, 'signers'), '-I', 'svrngs-release'];
  verify.push('-n', 'svrngs-release', '-s', join(get, 'SHA256SUMS.sshsig'));
  const sums = readFileSync(join(get, 'SHA256SUMS'));
  assert.equal(spawnSync('ssh-keygen', verify, { input: sums }).status, 0);
  assert.notEqual(spawnSync('ssh-keygen', verify, { input: `${sums}\n` }).status, 0);
  for (const file of ['svrngs-linux-x86_64.tar.gz', 'SHA256SUMS', 'install.sh']) {
    execFileSync('gpg', ['--verify', join(get, `${file}.sig`), join(get, file)], {
      env: f.env,
      stdio: 'ignore',
    });
  }
  assert.equal(
    readFileSync(join(get, 'install.sh'), 'utf8'),
    readFileSync(join(ROOT, 'web/install.sh'), 'utf8'),
  );
  assert.match(readFileSync(join(get, 'SHA256SUMS'), 'utf8'), /^[a-f0-9]{64}  install\.sh$/m);
  assert.match(f.git('ls-remote', '--tags', 'origin'), /refs\/tags\/v1\.0\.0/);
  const [, ...gh] = readFileSync(join(f.at, 'bin/gh.args'), 'utf8').split('\0').slice(0, -1);
  const notes = gh.splice(gh.indexOf('--notes'), 2)[1];
  assert.deepEqual(gh.slice(0, 6), [
    'create',
    'v1.0.0',
    '--verify-tag',
    '--latest',
    '--title',
    'V1.0.0',
  ]);
  assert.match(notes, /The first\./);
  assert.match(notes, /Signed by the svrngs release key, [0-9A-F]{40}:/);
  assert.doesNotMatch(notes, /Older\./);
  const files = [
    'svrngs-linux-x86_64.tar.gz',
    'svrngs-linux-x86_64.tar.gz.sig',
    'svrngs-windows-x86_64.tar.gz',
    'svrngs-windows-x86_64.tar.gz.sig',
    'svrngs-windows-x86_64.exe',
    'svrngs-windows-x86_64.exe.sig',
    'svrngs-page.tar.gz',
    'svrngs-page.tar.gz.sig',
    'SHA256SUMS',
    'SHA256SUMS.sig',
    'SHA256SUMS.sshsig',
  ];
  files.push(
    'install.sh',
    'install.sh.sig',
    'pack.json',
    'pack.json.sig',
    'svrngs-release-key.asc',
  );
  assert.deepEqual(gh.slice(6).sort(), files.map((n) => join(get, n)).sort());
  // The page is among what was signed, without the downloads beside it.
  assert.match(
    readFileSync(join(get, 'SHA256SUMS'), 'utf8'),
    /^[a-f0-9]{64}  svrngs-page\.tar\.gz$/m,
  );
  const paged = execFileSync('tar', ['-tzf', join(get, 'svrngs-page.tar.gz')], {
    encoding: 'utf8',
  });
  assert.match(paged, /^\.\/index\.html$/m);
  assert.doesNotMatch(paged, /\.tar\.gz$|\.exe$/m);
  // The rest is GitHub's: publish starts it with the tag, and reaches nothing else itself.
  const start = 'gh workflow run deploy.yml --ref main -f tag=v1.0.0';
  assert.equal(said.asked('gh').at(-1), start);
  for (const tool of ['deploy-relay', 'vercel', 'bump', 'canon_close'])
    assert.deepEqual(said.asked(tool), []);

  const out = f.release('deploy');
  assert.equal(out.status, 0, out.stderr);
  // The release on the relay, asked whether it runs it first, and before the page.
  assert.deepEqual(out.asked('deploy-relay'), [
    'deploy-relay --tag v1.0.0 --check',
    'deploy-relay --tag v1.0.0',
  ]);
  const deployed = out.all.indexOf('deploy-relay --tag v1.0.0');
  assert.ok(deployed < out.all.findIndex((l) => l.startsWith('vercel deploy')), out.all.join('\n'));
  // The page, published, and none of the Vercel CLI's files left in the site.
  assert.deepEqual(out.asked('vercel'), [
    `vercel link --yes --project svrngs-page --scope svrnmesh --cwd ${f.site}`,
    `vercel deploy --prod --yes --scope svrnmesh --cwd ${f.site}`,
  ]);
  for (const left of ['.vercel', '.env.local', '.gitignore'])
    assert.ok(!existsSync(join(f.site, left)), left);
  // canon's ended areas closed last, on origin's main, in a commit of the acts alone.
  const closed = f.git('rev-parse', 'origin/main');
  assert.equal(f.git('log', '-1', '--format=%s', closed), 'canon: close work.done');
  assert.equal(f.git('show', '--name-only', '--format=', closed), '.canon/acts.jsonl');
  assert.deepEqual(out.asked('canon_close'), ['canon_close --commit']);
  // The Arch package on origin's main, before it, and svrngs-omarchy's copy from it.
  const main = f.git('rev-parse', 'origin/main~1');
  assert.equal(f.git('show', `${main}:packaging/arch/PKGBUILD`), 'pkgver=1.0.0');
  assert.match(f.git('log', '-1', '--format=%B', main), /^v1\.0\.0: record the signed release/);
  assert.deepEqual(out.asked('bump'), [`bump 1.0.0 ${f.repo} origin/main`]);
  f.og('fetch', '-q', 'origin');
  assert.equal(f.og('show', 'origin/main:packaging/arch/svrngs-bin/PKGBUILD'), 'pkgver=1.0.0');
  assert.equal(
    f.og('log', '-1', '--format=%s', 'origin/main'),
    `svrngs-bin 1.0.0, copied from svrngs ${main.slice(0, 8)}`,
  );

  // Again: every step is done, so none is done twice.
  const resigned = f.release('publish');
  assert.equal(resigned.status, 0, resigned.stderr);
  assert.ok(!resigned.asked('gh').some((l) => l.startsWith('gh release create')));
  assert.equal(resigned.asked('gh').at(-1), start);
  const again = f.release('deploy');
  assert.equal(again.status, 0, again.stderr);
  assert.deepEqual(again.asked('vercel'), []);
  assert.deepEqual(again.asked('deploy-relay'), ['deploy-relay --tag v1.0.0 --check']);
  assert.deepEqual(again.asked('bump'), []);
  assert.ok(!again.asked('gh').some((l) => /release create|workflow run/.test(l)));
  assert.deepEqual(again.asked('canon_close'), ['canon_close --commit']);
  assert.equal(f.git('rev-parse', 'origin/main'), closed);
  assert.match(again.stderr, /v1\.0\.0 is out/);
});

test('deploy says the release is out and stops when canon_close could not judge an area', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  writeFileSync(join(f.at, 'canon.unjudged'), '');
  const said = f.release('deploy');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /could-not-judge {2}work\.x/);
  assert.match(
    said.stderr,
    /v1\.0\.0 is out, but canon's areas were not all judged or closed.*run the deploy workflow again/,
  );
});

test('publish refuses a site signed by a key that is not the release key at its commit, and tags nothing', (t) => {
  const f = fixture(t);
  keyed(f, { committed: false });
  const said = f.release('publish');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /it is not the release key at [0-9a-f]{8}/);
  assert.equal(f.git('tag', '-l'), '');
  assert.deepEqual([...said.asked('gh'), ...said.asked('vercel')], []);
});

test('deploy refuses a release whose files are not what was signed, and puts nothing out', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  writeFileSync(join(f.site, 'get/svrngs-page.tar.gz'), 'another page');
  const said = f.release('deploy');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /tagged already, but not as this build signed/);
  for (const tool of ['deploy-relay', 'vercel', 'bump', 'canon_close'])
    assert.deepEqual(said.asked(tool), []);
});

test('deploy publishes no page while the release is not on the relay', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  writeFileSync(join(f.at, 'relay.fails'), '');
  const said = f.release('deploy');
  assert.equal(said.status, 1, said.stderr);
  assert.match(
    said.stderr,
    /v1\.0\.0 is not on svrngs's relay, as above, so its page was not published/,
  );
  assert.deepEqual(said.asked('vercel'), []);
});

test('deploy refuses a page that serves other than what was signed', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  assert.equal(f.release('deploy').status, 0);
  writeFileSync(join(f.at, 'bin/live/install.sh'), 'echo another\n');
  const said = f.release('deploy');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /install\.sh is not what was signed/);
});

test('deploy waits while the page still serves the release before it', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  writeFileSync(join(f.at, 'bin/curl.late'), 'x\n'.repeat(6));
  const said = f.release('deploy');
  assert.equal(said.status, 0, said.stderr);
  // One ask before the page is published, then five more it waits past.
  assert.deepEqual(said.asked('sleep'), Array(5).fill('sleep 5'));
  assert.match(said.stderr, /v1\.0\.0's page serves what was signed/);
});

test('deploy leaves svrngs-omarchy alone while it has work of its own', (t) => {
  const f = fixture(t);
  keyed(f);
  assert.equal(f.release('publish').status, 0);
  f.og('commit', '-q', '--allow-empty', '-m', 'unpushed');
  const said = f.release('deploy');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /svrngs-omarchy is not its origin\/main as it is/);
  assert.deepEqual(said.asked('bump'), []);
});

test('a build never writes the index a hook names in GIT_INDEX_FILE', (t) => {
  const outer = process.env.GIT_INDEX_FILE;
  const index = join(realpathSync(mkdtempSync(join(tmpdir(), 'rel-index-'))), 'index');
  t.after(() => rmSync(dirname(index), { recursive: true, force: true }));
  writeFileSync(index, 'the commit being made\n');
  process.env.GIT_INDEX_FILE = index;
  try {
    assert.equal(fixture(t).release('build').status, 0);
  } finally {
    if (outer === undefined) delete process.env.GIT_INDEX_FILE;
    else process.env.GIT_INDEX_FILE = outer;
  }
  assert.equal(readFileSync(index, 'utf8'), 'the commit being made\n');
});

test('no step named refuses, naming the two', (t) => {
  const f = fixture(t);
  const said = f.release();
  assert.equal(said.status, 2, said.stderr);
  for (const step of ['build', 'publish'])
    assert.match(said.stderr, new RegExp(`  scripts/release\\.sh ${step} `));
  assert.deepEqual(said.asked('vercel'), []);
});

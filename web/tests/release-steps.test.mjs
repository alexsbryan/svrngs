// scripts/release.sh, its three steps typed with nothing after them (DESIGN
// §7): `build` builds the commit that set Cargo.toml's version, by that
// commit's own build scripts, in the worktree kept beside the checkout and
// under the gate lock, and saves what `sign` and `page` read; `sign` signs
// only a commit on origin/main whose tag does not exist; `page` publishes
// only a site whose sums the release key signed, and leaves none of the
// Vercel CLI's files in it.
//
// Each test makes a repository of its own, svrngs's files release.sh reads
// and two build scripts that say whose they are, with an origin of its own.
// lockf, npm, cargo, curl (a relay answering), vercel and gh are stand-ins
// on PATH that keep what they were asked, so nothing is built, locked,
// fetched, published or asked of the internet. gpg is real, its home an empty folder, so no key
// this computer keeps can sign; the signing test makes a throwaway key
// there. The signed site is v1.11.2's own sums and signature
// (crates/svrngs-node/tests/fixtures/).
//
// Each commit of the fixture is noted as passing the whole check on macOS
// and on Linux, as scripts/verdicts.py notes it, which build asks for.
//
// Planted, each watched failing: the default commit taken as HEAD, or as the
// last to change Cargo.toml; the build scripts run from the checkout, not
// the release tree; the build run without the gate lock; target/debug kept;
// cr-sqlite's crates not fetched before the size budget's list;
// a commit with no whole check from macOS and Linux built, or one with a
// failed step, or a step neither could judge;
// the tree's own changes not refused; state that is missing not refused; a
// tag that exists or a commit not on origin/main not refused; an argument
// after sign taken; the signature's check removed (the unsigned site and
// the changed one deployed); and the Vercel CLI's files left in the site.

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
const SIGNED = join(ROOT, 'crates/svrngs-node/tests/fixtures/v1.11.2');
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
  cargo: '',
  curl: '',
  // Each argument apart, since the notes are lines of their own.
  gh: 'printf "%s\\0" "$@" >"$0.args"',
  vercel:
    'for a in "$@"; do [ "$prev" = --cwd ] && cwd=$a; prev=$a; done\n' +
    '[ "$1" != link ] || { mkdir -p "$cwd/.vercel"; touch "$cwd/.env.local" "$cwd/.gitignore"; }',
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
        `mkdir -p "$2"\necho ${whose} >"$2/index.html"\n` +
        'if [ -n "$SVRNGS_WINDOWS_RELEASE" ]; then cp "$SVRNGS_WINDOWS_RELEASE" "$2/windows.json"; fi\n',
      0o755,
    );
    put(
      'scripts/build-release.sh',
      `#!/bin/sh\nmkdir -p "$2/get" && cd "$2/get"\necho ${whose} >svrngs-linux-x86_64.tar.gz\nshasum -a 256 svrngs-linux-x86_64.tar.gz >SHA256SUMS\n`,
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
  put(
    'scripts/lean_check.py',
    'import sys\nassert sys.argv[1:] == ["--unshipped"]\nprint("apps/example/app.js")\n',
  );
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
  checked(prepare);
  checked(after);
  mkdirSync(join(at, 'bin'));
  mkdirSync(join(at, 'gpg'), { mode: 0o700 });
  for (const [name, body] of Object.entries(STANDS_IN)) {
    writeFileSync(join(at, 'bin', name), `#!/bin/sh\necho "${name} $*" >>"${asked}"\n${body}\n`);
    chmodSync(join(at, 'bin', name), 0o755);
  }
  return {
    at,
    repo,
    work,
    git,
    put,
    checked,
    prepare,
    after,
    env,
    site: join(work, 'target/release-site'),
    release(...args) {
      rmSync(asked, { force: true });
      const said = spawnSync(join(repo, 'scripts/release.sh'), args, { env, encoding: 'utf8' });
      const all = existsSync(asked) ? readFileSync(asked, 'utf8').trim().split('\n') : [];
      return { ...said, asked: (tool) => all.filter((l) => l.startsWith(`${tool} `)) };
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
  assert.equal(built.stdout, '  scripts/release.sh sign\n');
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
  assert.equal(built.asked('lockf').length, 1);
  assert.match(built.asked('lockf')[0], /^lockf -k \/tmp\/svrngs-gate\.lock bash -c /);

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

test('build refuses a commit with no passing whole check from macOS and from Linux, and builds nothing', (t) => {
  const f = fixture(t);
  const refused = (because) => {
    const said = f.release('build');
    assert.equal(said.status, 1, said.stderr);
    assert.match(said.stderr, because);
    assert.match(
      said.stderr,
      /has not passed the whole check on both systems, as above, so nothing was built/,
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
  assert.equal(f.release('build').status, 0);
});

test('Windows release setup and update use the executable from the verified run for this commit', (t) => {
  const f = fixture(t);
  const executable = 'Windows release fixture';
  f.env.SVRNGS_WINDOWS_RUN = '73';
  const gh = join(f.at, 'bin/gh');
  const artifact = (head) => `#!/bin/sh
case "$1" in
  api) case "$4" in *head_sha*) head=' ${head}';; esac
       echo ".github/workflows/windows-release.yml main workflow_dispatch success$head" ;;
  run) [ "$3" = 73 ] && [ "$5" = windows-x86_64 ] || exit 1
       printf '%s' '${executable}' >"$7/svrngs.exe" ;;
  *) exit 1 ;;
esac
`;
  writeFileSync(gh, artifact(f.after));
  const wrong = f.release('build');
  assert.equal(wrong.status, 1, wrong.stderr);
  assert.match(wrong.stderr, /did not succeed on main for this release commit/);

  writeFileSync(gh, artifact(f.prepare));
  const built = f.release('build');
  assert.equal(built.status, 0, built.stderr);
  const get = join(f.site, 'get');
  const exe = join(get, 'svrngs-windows-x86_64.exe');
  const archive = join(get, 'svrngs-windows-x86_64.tar.gz');
  assert.equal(readFileSync(exe, 'utf8'), executable);
  assert.equal(
    execFileSync('tar', ['-xOf', archive, 'svrngs.exe'], { encoding: 'utf8' }),
    executable,
  );
  const command = JSON.parse(readFileSync(join(f.site, 'windows.json'), 'utf8'));
  assert.match(command, /\/releases\/download\/v1\.0\.0\/svrngs-windows-x86_64\.exe/);
  for (const file of [exe, archive])
    assert.ok(
      command.includes(
        execFileSync('shasum', ['-a', '256', file], { encoding: 'utf8' }).split(' ')[0],
      ),
    );
  execFileSync('shasum', ['-a', '256', '-c', 'SHA256SUMS'], { cwd: get, stdio: 'ignore' });
});

test('sign and page refuse when nothing is built, and take nothing after them', (t) => {
  const f = fixture(t);
  for (const step of ['sign', 'page']) {
    const said = f.release(step);
    assert.equal(said.status, 1, said.stderr);
    assert.match(said.stderr, /there is no release built/);
    assert.match(said.stderr, /scripts\/release\.sh build/);
    const more = f.release(step, 'v1.0.0', f.prepare, f.site);
    assert.equal(more.status, 1, more.stderr);
    assert.match(more.stderr, /takes nothing after it/);
    assert.deepEqual([...said.asked('gh'), ...said.asked('vercel')], []);
  }
});

test('sign refuses a version already tagged', (t) => {
  const f = fixture(t);
  assert.equal(f.release('build').status, 0);
  f.git('tag', 'v1.0.0', f.prepare);
  const said = f.release('sign');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /v1\.0\.0 is tagged already/);
  assert.deepEqual(said.asked('gh'), []);
  assert.ok(!existsSync(join(f.site, 'get/SHA256SUMS.sig')));
});

test('sign refuses a commit not on origin/main, and tags nothing', (t) => {
  const f = fixture(t);
  f.put('Cargo.toml', '[workspace.package]\nversion = "1.0.1"\n');
  f.git('commit', '-q', '-am', 'prepare V1.0.1, not pushed');
  f.checked(f.git('rev-parse', 'HEAD'));
  assert.equal(f.release('build').status, 0);
  const said = f.release('sign');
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
  const gpg = (...args) => execFileSync('gpg', args, { env: f.env, encoding: 'utf8' });
  const listed = gpg('--list-secret-keys', '--with-keygrip', '--with-colons', 'svrngs releases');
  const grip = listed.split('\n').find((line) => line.startsWith('grp:'));
  writeFileSync(join(f.env.GNUPGHOME, 'sshcontrol'), `${grip.split(':')[9]}\n`);
  writeFileSync(join(f.env.GNUPGHOME, 'gpg-agent.conf'), 'enable-ssh-support\n');
  spawnSync('gpgconf', ['--kill', 'gpg-agent'], { env: f.env });
}

test('sign signs each download, the sums and the installer, tags the commit and makes the release', (t) => {
  const f = fixture(t);
  assert.equal(f.release('build').status, 0);
  execFileSync(
    'gpg',
    [
      '--batch',
      '--passphrase',
      '',
      '--quick-generate-key',
      'svrngs releases',
      'ed25519',
      'sign',
      '1d',
    ],
    {
      env: f.env,
      stdio: 'ignore',
    },
  );
  const get = join(f.site, 'get');
  // An agent that does not offer the key to ssh-keygen: nothing is signed,
  // and the refusal gives the lines that set it, once.
  const unset = f.release('sign');
  assert.equal(unset.status, 1, unset.stderr);
  assert.match(unset.stderr, /does not offer the release key to ssh-keygen, so nothing was signed/);
  assert.match(unset.stderr, /echo [0-9A-F]{40} >>.*\/sshcontrol\n {2}gpgconf --kill gpg-agent/);
  assert.ok(!existsSync(join(get, 'SHA256SUMS.sig')), 'signed before the agent was asked');
  assert.equal(f.git('tag', '-l'), '');
  offersToSsh(f);
  const said = f.release('sign');
  assert.equal(said.status, 0, said.stderr);
  assert.equal(said.stdout, '  scripts/release.sh page\n');
  // What changed in the interface, shown before the passphrase.
  assert.match(said.stderr, /The interface since the first commit, to [0-9a-f]{40}/);
  // The sums' SSH signature, by the same key, as install.sh checks it with
  // ssh-keygen; sums changed after are refused by it.
  const listed = execFileSync('gpg', ['--list-keys', '--with-colons', 'svrngs releases'], {
    env: f.env,
    encoding: 'utf8',
  });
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
  execFileSync('shasum', ['-a', '256', '-c', 'SHA256SUMS'], { cwd: get, stdio: 'ignore' });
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
    'SHA256SUMS',
    'SHA256SUMS.sig',
    'SHA256SUMS.sshsig',
  ];
  files.push('install.sh', 'install.sh.sig', 'svrngs-release-key.asc');
  assert.deepEqual(gh.slice(6).sort(), files.map((n) => join(get, n)).sort());
});

// The fixture built, its sums replaced by `sums` and, if given, `sig`.
function built(t, sums, sig) {
  const f = fixture(t);
  assert.equal(f.release('build').status, 0);
  writeFileSync(join(f.site, 'get/SHA256SUMS'), sums);
  rmSync(join(f.site, 'get/SHA256SUMS.sig'), { force: true });
  if (sig) writeFileSync(join(f.site, 'get/SHA256SUMS.sig'), sig);
  return f;
}

const SUMS = readFileSync(join(SIGNED, 'SHA256SUMS'));
const SIG = readFileSync(join(SIGNED, 'SHA256SUMS.sig'));

test('page refuses an unsigned site, and deploys nothing', (t) => {
  const f = built(t, SUMS);
  const said = f.release('page');
  assert.equal(said.status, 1, said.stderr);
  assert.match(said.stderr, /has no valid signature by the release key/);
  assert.match(said.stderr, /scripts\/release\.sh sign/);
  assert.deepEqual(said.asked('vercel'), []);
});

test('page refuses sums changed after they were signed', (t) => {
  const f = built(t, Buffer.concat([SUMS, Buffer.from('\n')]), SIG);
  const said = f.release('page');
  assert.equal(said.status, 1, said.stderr);
  assert.deepEqual(said.asked('vercel'), []);
});

test('page deploys a site the release key signed, and leaves none of the Vercel CLI’s files in it', (t) => {
  const f = built(t, SUMS, SIG);
  const said = f.release('page');
  assert.equal(said.status, 0, said.stderr);
  assert.deepEqual(said.asked('vercel'), [
    `vercel link --yes --project svrngs-page --scope svrnmesh --cwd ${f.site}`,
    `vercel deploy --prod --yes --scope svrnmesh --cwd ${f.site}`,
  ]);
  for (const left of ['.vercel', '.env.local', '.gitignore'])
    assert.ok(!existsSync(join(f.site, left)), left);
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

test('no step named refuses, naming the three', (t) => {
  const f = fixture(t);
  const said = f.release();
  assert.equal(said.status, 2, said.stderr);
  for (const step of ['build', 'sign', 'page'])
    assert.match(said.stderr, new RegExp(`  scripts/release\\.sh ${step} `));
  assert.deepEqual(said.asked('vercel'), []);
});

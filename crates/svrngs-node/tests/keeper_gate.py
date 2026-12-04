"""Test fixture: what only the gate image's Linux judges, each test by name.

`keeper e2e`: each case in a private systemd user manager of its own, with
a scratch home and the gate's delegated cgroup, its cpu, io, memory and pids
controllers handed on to it: the WebKit cases with the built keeper beside
them (`--test browser`), the node's own cases each in a unit (`--lib`), and
Keeper on that real systemd, apps/svrngs-keeper/tests/host.sh (`--host`).

`linux host` (`--by-name`): the rest, each run here by name, grouped as
cargo takes them (`-p <package>`, `--lib` or `--test <target>`, then names).

Each name must run one test that passes: a name that matched none is
never-ran, never a pass. On another system than Linux there is nothing here
to judge (check.sh's could-not-judge); on Linux outside the gate image it is
never-ran.
"""
import argparse
from contextlib import contextmanager
from functools import partial
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
import time

# How long the gate waits for what it claims before it says it did not: the
# tests' hang guard (crates/svrngs-node/tests/common/timing.rs `HANG_GUARD`),
# far past anything load reaches.
HANG_GUARD_S = 120


def built_test(env, *target):
    built = sp.run(
        ['cargo', 'test', '--locked', '-p', 'svrngs-node', *target,
         '--no-run', '--message-format=json-render-diagnostics'],
        env=env, text=True, stdout=sp.PIPE, check=True,
    )
    name = 'browser' if target == ('--test', 'browser') else 'svrngs_node'
    (binary,) = (Path(item['executable']) for line in built.stdout.splitlines()
                 if (item := json.loads(line)).get('executable')
                 and item['profile']['test'] and item['target']['name'] == name)
    return binary


def require_gate(why):
    # On another system there is nothing here to judge, which check.sh says
    # apart and does not fail on (its `could-not-judge`); on Linux the gate
    # image is owed, so there it is never-ran, below.
    if sys.platform != 'linux':
        said = Path('target/could-not-judge')
        said.mkdir(parents=True, exist_ok=True)
        (said / f"{os.environ.get('SVRNGS_STEP', 'keeper e2e')}.step").write_text(
            f"{why}, and this computer is not Linux: the gate image judges them (scripts/gate/README.md)")
        raise SystemExit(0)
    if not Path('/run/.containerenv').exists() or Path.cwd() != Path('/work'):
        raise SystemExit('never-ran: these tests need the disposable svrngs-gate container')
    if not Path('/run/systemd/system').is_dir():
        raise SystemExit('never-ran: rebuild svrngs-gate for its private systemd user manager')


@contextmanager
def user_manager():
    with tempfile.TemporaryDirectory(prefix='svrngs-keeper-test-') as scratch:
        home = Path(scratch)
        runtime = home / 'runtime'
        runtime.mkdir(mode=0o700)
        (home / '.config/systemd/user').mkdir(parents=True)
        bus_address = f'unix:path={runtime}/bus'
        env = dict(os.environ, HOME=scratch, XDG_CONFIG_HOME=str(home / '.config'),
                   XDG_RUNTIME_DIR=str(runtime), SVRNGS_DIR=str(home / 'node'),
                   DBUS_SESSION_BUS_ADDRESS=bus_address, TOKIO_WORKER_THREADS='4')
        # Name the subtree as a real login manager's, as job::unit_of reads it,
        # and hand it every controller the gate's cgroup has (delegate.sh), as
        # logind's user@.service is delegated them. With none handed on,
        # Keeper read no MemoryCurrent and said its rules wait for a start
        # (host.sh "rules: not taken as it runs"); with cpu alone withheld,
        # systemd said CPUWeight=1 and the kernel had no cpu.weight (host.sh
        # "the slice's cpu.weight"): the gate image, 2026-12-04.
        top = Path('/sys/fs/cgroup') / home.name
        cg = top / f'user@{os.getuid()}.service'
        cg.mkdir(parents=True)
        given = (top / 'cgroup.controllers').read_text().split()
        (top / 'cgroup.subtree_control').write_text(' '.join(f'+{c}' for c in given))
        with sp.Popen(['dbus-daemon', '--session', '--nofork', '--address=' + bus_address], env=env) as bus:
            try:
                with sp.Popen(['systemd', '--user'], env=env,
                              preexec_fn=lambda: (cg / 'cgroup.procs').write_text(str(os.getpid()))) as manager:
                    try:
                        began = time.monotonic()
                        while time.monotonic() - began < HANG_GUARD_S:
                            if manager.poll() is not None:
                                raise RuntimeError(f'private user manager exited {manager.returncode}')
                            if (runtime / 'systemd/private').exists():
                                status = sp.run(['systemctl', '--user', 'is-system-running'], env=env,
                                                capture_output=True, text=True)
                                if status.stdout.strip() in ('running', 'degraded'):
                                    break
                            time.sleep(.05)
                        else:
                            raise RuntimeError('private user manager did not start within the hang guard')
                        yield home, env
                    finally:
                        if manager.poll() is None:
                            manager.terminate()
            finally:
                bus.terminate()


def in_unit(home, env, binary, name, extra=''):
    # Share judges the door's sign-in chain, so this is a real enabled unit,
    # not a transient systemd-run job, and it runs only when we start it.
    unit = 'svrngs-keeper-test-gate.service'
    log = home / 'test.log'
    keys = ('HOME', 'XDG_RUNTIME_DIR', 'SVRNGS_DIR', 'DBUS_SESSION_BUS_ADDRESS',
            'TOKIO_WORKER_THREADS', 'PATH', 'PLAYWRIGHT_BROWSERS_PATH')
    settings = ''.join(f'Environment={k}={env[k]}\n' for k in keys)
    units = home / '.config/systemd/user'
    (units / unit).write_text(
        f'[Service]\nType=oneshot\nWorkingDirectory=/work\n'
        f'{settings}Environment=SVRNGS_RUN_PAGE_DEMO=scratch\n{extra}'
        f'ExecStart={json.dumps(str(binary))} --ignored --exact {name} --nocapture\n'
        f'StandardOutput=append:{log}\nStandardError=inherit\n'
        'TimeoutStartSec=180\n[Install]\nWantedBy=default.target\n'
    )
    ctl = partial(sp.run, env=env)
    try:
        ctl(['systemctl', '--user', 'enable', unit], check=True)
        out = ctl(['systemctl', '--user', 'start', unit], check=False)
        text = log.read_text() if log.exists() else ''
        print(text, end='', flush=True)
        return out, text
    finally:
        coder = 'svrngs-keeper-test-page-coder.service'
        running = [coder, unit] if (units / coder).exists() else [unit]
        ctl(['systemctl', '--user', 'stop', *running], check=False)


def passed(text, names):
    # libtest's own count, so a name that matched no test is never a pass.
    return any(line.startswith(f'test result: ok. {len(names)} passed; 0 failed; 0 ignored;')
               for line in text.splitlines())


def exact(home, env, binary, name):
    print(f'keeper e2e: {name}', flush=True)
    out, text = in_unit(home, env, binary, name)
    if out.returncode:
        raise SystemExit(out.returncode)
    if not passed(text, [name]):
        raise SystemExit(f'never-ran: expected exactly one passing test: {name}')


def host(script, keeper):
    # Keeper on the private manager, as a person's own runs it.
    print(f'keeper e2e: {script}', flush=True)
    with user_manager() as (home, private):
        shutil.copy2(keeper, home)
        out = sp.run(['sh', script, str(home / 'svrngs-keeper')],
                     env=dict(private, HANG_GUARD_S=str(HANG_GUARD_S)))
    if out.returncode:
        raise SystemExit(out.returncode)


def groups(args):
    """`-p <package>`, `--lib` or `--test <target>`, then the names each runs."""
    package, target, said = 'svrngs-node', None, []
    while args:
        word, args = args[0], args[1:]
        if word == '-p':
            package, args = args[0], args[1:]
        elif word == '--lib':
            target = ('--lib',)
        elif word == '--test':
            target, args = ('--test', args[0]), args[1:]
        elif target is None:
            raise SystemExit(f'{word}: name --lib or --test <target> before a test')
        elif said and said[-1][:2] == (package, target):
            said[-1][2].append(word)
        else:
            said.append((package, target, [word]))
    return said


def by_name(said):
    env = dict(os.environ, TOKIO_WORKER_THREADS='4')
    for package, target, names in said:
        # As a person runs them, one at a time.
        argv = ['cargo', 'test', '--locked', '-p', package, *target, '--',
                '--ignored', '--exact', '--test-threads=1', *names]
        print(f'linux host: {" ".join(argv)}', flush=True)
        out = sp.run(argv, env=env, text=True, stdout=sp.PIPE)
        print(out.stdout, end='', flush=True)
        if out.returncode:
            raise SystemExit(out.returncode)
        if not passed(out.stdout, names):
            raise SystemExit(f'never-ran: expected exactly {len(names)} passing: {" ".join(names)}')


def main():
    if sys.argv[1:2] == ['--by-name']:
        require_gate("another account by /etc/subuid, and a network namespace of a test's own, are Linux's")
        return by_name(groups(sys.argv[2:]))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--test', choices=['browser'], required=True)
    parser.add_argument('browser', nargs='+')
    parser.add_argument('--lib', nargs='+', required=True)
    parser.add_argument('--host', required=True)
    cases = parser.parse_args()
    env = dict(os.environ, TOKIO_WORKER_THREADS='4')
    require_gate("systemd's units are Linux's")
    renewal = built_test(env, '--lib')
    for name in cases.lib:
        with user_manager() as (home, private):
            exact(home, private, renewal, name)
    sp.run(['cargo', 'build', '--quiet', '--locked', '-p', 'svrngs-keeper'], env=env, check=True)
    keeper = Path(env.get('CARGO_TARGET_DIR', 'target')) / 'debug/svrngs-keeper'
    host(cases.host, keeper)
    browser = built_test(env, '--test', cases.test)
    for name in cases.browser:
        # Each WebKit case runs and keeps the same named card; never share that home.
        with user_manager() as (home, private):
            shutil.copy2(browser, home / 'browser')
            shutil.copy2(keeper, home)
            exact(home, private, home / 'browser', name)


if __name__ == '__main__':
    main()

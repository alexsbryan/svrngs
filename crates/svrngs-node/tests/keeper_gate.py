"""Test fixture: what only the gate image's Linux judges, each test by name.

`keeper e2e`: each case in a private systemd user manager of its own, with
a scratch home and the gate's delegated cgroup, its cpu, io, memory and pids
controllers handed on to it: the WebKit cases with the built keeper beside
them (`--test browser`), the node's own cases each in a unit (`--lib`), and
Keeper on that real systemd, apps/svrngs-keeper/tests/host.sh (`--host`).

`gate image` (`--image`): what the image gives each computer the acceptance
suite starts, held on one private user manager (scripts/gate/README.md, "A
computer in the gate").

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
import socket
import subprocess as sp
import sys
import tempfile
import time
import urllib.request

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


# journald's stream socket, which the gate's entrypoint starts (delegate.sh).
JOURNAL = '/run/systemd/journal/stdout'
# What the gate image builds for a computer's podman (scripts/gate/Containerfile):
# its storage, beside the one shared store, and the stand-in's image there.
STORAGE = '/usr/lib/svrngs-gate/storage.conf'
STANDIN = '/usr/lib/svrngs-gate/standin.ref'


@contextmanager
def journal_stream(identifier):
    """A stream into the journal and its JOURNAL_STREAM, as systemd gives a
    unit whose output is the journal: user@.service's manager, so given its
    stderr, logs to the journal itself, as on a computer. Given none, it
    logs to the console, and the journal had no unit's result in it (the
    gate image, 2026-12-04). The header is journald's stdout protocol:
    identifier, unit, priority, level prefix, then syslog, kmsg, console."""
    if not Path(JOURNAL).is_socket():
        raise SystemExit('never-ran: rebuild svrngs-gate for its journald (scripts/gate/delegate.sh)')
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as stream:
        stream.connect(JOURNAL)
        stream.shutdown(socket.SHUT_RD)
        stream.sendall(f'{identifier}\n\n6\n0\n0\n0\n0\n'.encode())
        st = os.fstat(stream.fileno())
        yield stream.fileno(), f'{st.st_dev}:{st.st_ino}'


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
                   DBUS_SESSION_BUS_ADDRESS=bus_address, TOKIO_WORKER_THREADS='4',
                   CONTAINERS_STORAGE_CONF=STORAGE)
        # Name the subtree as a real login manager's, as job::unit_of reads it,
        # and hand it every controller the gate's cgroup has (delegate.sh), as
        # logind's user@.service is delegated them. With none handed on,
        # Keeper read no MemoryCurrent and said its rules wait for a start
        # (host.sh "rules: not taken as it runs"); with cpu alone withheld,
        # systemd said CPUWeight=1 and the kernel had no cpu.weight (host.sh
        # "the slice's cpu.weight"): the gate image, 2026-12-04.
        # Its manager in the unit's init.scope, as user@.service's
        # DelegateSubgroup puts it, under a slice of the computer's own (a
        # login's is user-<uid>.slice): journald names an entry's user unit
        # only below a slice, and the manager's own entries, a unit's result
        # among them, are `_SYSTEMD_USER_UNIT=init.scope` there
        # (apps/svrngs-keeper/src/systemd.rs `JOURNAL_BY`).
        top = Path('/sys/fs/cgroup') / f'{home.name}.slice'
        cg = top / f'user@{os.getuid()}.service'
        (cg / 'init.scope').mkdir(parents=True)
        given = (top / 'cgroup.controllers').read_text().split()
        (top / 'cgroup.subtree_control').write_text(' '.join(f'+{c}' for c in given))
        with sp.Popen(['dbus-daemon', '--session', '--nofork', '--address=' + bus_address], env=env) as bus, \
                journal_stream('systemd') as (stream, journal):
            try:
                with sp.Popen(['systemd', '--user'], env=dict(env, JOURNAL_STREAM=journal), stderr=stream,
                              preexec_fn=lambda: (cg / 'init.scope/cgroup.procs').write_text(str(os.getpid()))) as manager:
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


class Computer:
    """A private user manager, as the acceptance suite's computers stand on
    it, asked only as a person's own tools ask it."""

    def __init__(self, home, env):
        self.home, self.env = home, env

    def run(self, *argv, check=True):
        out = sp.run(argv, env=self.env, capture_output=True, text=True)
        if check and out.returncode:
            raise SystemExit(f'gate image: {" ".join(argv)} exited {out.returncode}: {out.stderr.strip()}')
        return out

    def show(self, unit, *props):
        said = self.run('systemctl', '--user', 'show', unit, '-p', ','.join(props)).stdout
        return dict(line.split('=', 1) for line in said.splitlines() if '=' in line)

    def keep(self, unit, service):
        # Type=exec: started once its program runs, its rules applied. As
        # Type=simple a start returned at the fork, and the program read
        # oom_score_adj 200, the gate's, not its 500 (the gate image,
        # 2026-12-04).
        (self.home / '.config/systemd/user' / unit).write_text(f'[Service]\nType=exec\n{service}')
        self.run('systemctl', '--user', 'daemon-reload')
        self.run('systemctl', '--user', 'start', unit)

    def until(self, unit, prop, wanted):
        began = time.monotonic()
        while (now := self.show(unit, prop).get(prop)) not in wanted:
            if time.monotonic() - began > HANG_GUARD_S:
                raise SystemExit(f'gate image: {unit} {prop}={now}, not {wanted}, within the hang guard')
            time.sleep(.05)
        return now


def judge(what, said, wanted):
    if said != wanted:
        raise SystemExit(f'gate image: {what} is {said!r}, not {wanted!r}')
    print(f'gate image: {what} {said!r}', flush=True)


def held_to_rules(pc):
    """A unit's rules are the kernel's, as Keeper's are on a computer
    (apps/svrngs-keeper/src/rules.rs): each controller delegate.sh and
    user_manager hand on is there to hold them."""
    pc.keep('gate-rules.service', 'ExecStart=/bin/sleep infinity\nCPUWeight=50\nCPUQuota=20%\n'
            'IOWeight=200\nMemoryMax=100M\nOOMScoreAdjust=500\n')
    said = pc.show('gate-rules.service', 'ControlGroup', 'MainPID')
    cg = Path('/sys/fs/cgroup' + said['ControlGroup'])
    read = lambda name: (cg / name).read_text().strip() if (cg / name).exists() else 'missing'
    judge("the unit's cpu.weight", read('cpu.weight'), '50')
    judge("the unit's cpu.max", read('cpu.max'), '20000 100000')
    judge("the unit's io.weight", read('io.weight'), 'default 200')
    judge("the unit's memory.max", read('memory.max'), str(100 << 20))
    judge("its program's oom_score_adj", Path(f"/proc/{said['MainPID']}/oom_score_adj").read_text().strip(), '500')
    pc.run('systemctl', '--user', 'stop', 'gate-rules.service')


def stopped_for_memory(pc):
    """A program past its MemoryMax is killed by the kernel, and systemd
    says why in the unit and in the journal, as Keeper reads it
    (apps/svrngs-keeper/src/systemd.rs `results`)."""
    pc.keep('gate-oom.service', 'ExecStart=/usr/bin/python3 -c "import time; held = b\'x\' * (256 << 20); '
            'time.sleep(600)"\nMemoryMax=64M\nMemorySwapMax=0\n')
    pc.until('gate-oom.service', 'ActiveState', ('failed',))
    judge("a unit past its MemoryMax: its Result", pc.show('gate-oom.service', 'Result')['Result'], 'oom-kill')
    # Keeper's query, and this computer's slice: every computer here is the
    # one account, so they share one user journal, and a second run in one
    # container read the first's result too, ['oom-kill', 'oom-kill'] (the
    # gate image, 2026-12-04).
    journal = pc.run('journalctl', '--user', '_SYSTEMD_USER_UNIT=init.scope', 'USER_UNIT=gate-oom.service',
                     f'_SYSTEMD_SLICE={pc.home.name}.slice', '-o', 'json', '--output-fields=UNIT_RESULT',
                     check=False)
    results = [json.loads(line).get('UNIT_RESULT') for line in journal.stdout.splitlines()]
    judge("the journal's results for it, by `journalctl --user`", [r for r in results if r] or journal.stderr.strip(),
          ['oom-kill'])


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def get(port, path):
    began = time.monotonic()
    while True:
        try:
            with urllib.request.urlopen(f'http://127.0.0.1:{port}{path}', timeout=HANG_GUARD_S) as answer:
                return answer.read().decode()
        except OSError as e:
            if time.monotonic() - began > HANG_GUARD_S:
                raise SystemExit(f'gate image: nothing answered {path} on {port} within the hang guard: {e}')
            time.sleep(.05)


def standin_kept(pc):
    """The stand-in kept as a unit (standin.sh): it says what it started
    with, ends itself on SIGTERM, saving first when told, and what it eats
    is held to MemoryMax."""
    port, folder = free_port(), pc.home / 'standin'
    # How its program ended, as systemd tells ExecStopPost: read after the
    # stop, the stopped unit was unloaded and showed ExecMainCode=0.
    ended = pc.home / 'standin-ended'
    pc.keep('gate-standin.service', f'ExecStart=/usr/local/bin/standin --port {port} --dir {folder} --save\n'
            f'ExecStopPost=/bin/sh -c \'echo "$EXIT_CODE $EXIT_STATUS" >{ended}\'\n')
    judge("the kept stand-in's /started, its arguments",
          get(port, '/started').splitlines()[0], f'args: /usr/local/bin/standin --port {port} --dir {folder} --save')
    pc.run('systemctl', '--user', 'stop', 'gate-standin.service')
    judge('the stand-in stopped by SIGTERM: how it ended, its own exit or the signal',
          ended.read_text().strip(), 'exited 0')
    judge('it saved as it stopped', (folder / 'saved').exists(), True)
    pc.keep('gate-standin-eats.service',
            f'ExecStart=/usr/local/bin/standin --never-listen --eat 128 --dir {folder}\nMemoryMax=64M\nMemorySwapMax=0\n')
    pc.until('gate-standin-eats.service', 'ActiveState', ('failed',))
    judge('the stand-in eating 128 MB under a MemoryMax of 64M: its Result',
          pc.show('gate-standin-eats.service', 'Result')['Result'], 'oom-kill')
    crashed = pc.run('standin', '--dir', str(pc.home / 'crashes'), '--crash-first', '1', check=False)
    judge('the stand-in told to crash at its first start: its exit', crashed.returncode, 1)


def standin_contained(pc):
    """The stand-in's image, in the store every computer's podman reads
    (scripts/gate/storage.conf), runs with no pull; it says what it started
    with, ends itself on podman's stop, and saves first when told."""
    ref = Path(STANDIN).read_text().strip()
    judge("the stand-in's image, in this computer's podman", pc.run('podman', 'image', 'exists', ref,
                                                                    check=False).returncode, 0)
    # The gate's network, so the claim is the image and the store, not
    # slirp4netns, which give's tests and the scenes hold.
    port, name = free_port(), 'gate-standin'
    pc.run('podman', 'run', '-d', '--pull=never', '--name', name, '--network', 'host',
           '-v', f'{name}:/data', ref, '--port', str(port), '--save')
    judge("the contained stand-in's /started, its arguments", get(port, '/started').splitlines()[0],
          f'args: /usr/local/bin/standin --port {port} --save')
    try:
        pc.run('podman', 'stop', '-t', str(HANG_GUARD_S), name)
        judge("the stand-in stopped by podman: its exit, its own", pc.run(
            'podman', 'inspect', '--format', '{{.State.ExitCode}}', name).stdout.strip(), '0')
        judge('it saved as it stopped', pc.run('podman', 'run', '--rm', '--pull=never', '-v', f'{name}:/data',
                                              '--entrypoint', 'cat', ref, '/data/saved', check=False).returncode, 0)
    finally:
        pc.run('podman', 'rm', '-f', name, check=False)
        pc.run('podman', 'volume', 'rm', '-f', name, check=False)


def lingers(pc):
    """The gate's loginctl (scripts/gate/loginctl), the one Keeper finds on
    PATH, holds this computer's linger as logind would."""
    judge('the loginctl on PATH', shutil.which('loginctl', path=pc.env['PATH']), '/usr/local/bin/loginctl')
    user = os.environ['USER']
    linger = lambda: pc.run('loginctl', 'show-user', user, '--property=Linger').stdout.strip()
    judge('its linger before any is asked', linger(), 'Linger=no')
    pc.run('loginctl', 'enable-linger', user)
    judge('its linger once enabled', linger(), 'Linger=yes')
    pc.run('loginctl', 'disable-linger', user)
    (pc.home / '.svrngs-gate/linger-refused').touch()
    refused = pc.run('loginctl', 'enable-linger', user, check=False)
    judge('enable-linger where it is refused: its exit, and the linger', (refused.returncode, linger()), (1, 'Linger=no'))


def image():
    require_gate("systemd's units and the journal are Linux's")
    if not Path(STANDIN).exists():
        raise SystemExit('never-ran: rebuild svrngs-gate for its stand-in and shared image store')
    with user_manager() as (home, env):
        pc = Computer(home, env)
        stopped_for_memory(pc)
        held_to_rules(pc)
        standin_kept(pc)
        standin_contained(pc)
        lingers(pc)


def main():
    if sys.argv[1:2] == ['--image']:
        return image()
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

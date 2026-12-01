"""The lender's hold ("I'm using it") across two computers, from one commit.

This Mac is Mei, a member, and a second computer of no group that borrows by
a link. The Fedora box is Lin, who lends llama-server to Hold Demo and takes
it back with `svrngs mine` (svrn-docs rings/current/LENDER_HOLD.md §6). Each
step asserts states; every wait is a hang guard, and times are readings,
never claims. Run it as `sh demo/runs/lender-hold/run.sh <commit>`.

Each step prints one JSON line. The run writes
demo/runs/lender-hold/<date>-<commit>/result.json and README.md, with one of
four verdicts per step: passed, failed, could-not-judge, never-ran.
`--self-test` runs the pure helpers against planted inputs, offline.
"""
import argparse
from datetime import datetime, timezone
from enum import Enum
import http.client
import json
import os
from pathlib import Path
import re
import select
import shlex
import signal
import subprocess as sp
import sys
import tempfile
import threading
import time
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
# A lock lets what was open run this long, then cuts it: the door's grace
# (crates/svrngs-node/src/door/limit.rs `WINDOW`, door/mine.rs).
GRACE = 30
LEND, GROUP, CLUB, LIBRARY = 'model', 'Hold Demo', 'Film Club', "Lin's Library"
LIN, MEI = 'Lin', 'Mei'
DIR_A, DIR_B = '.svrngs-hold-demo', '.svrngs-hold-demo-b'
REMOTE_TMP = '/tmp/svrngs-hold-demo'
RUST_LOG = 'error,door=debug,origin=debug,lend=debug,play=debug,borrow=debug'
CHAT = '/v1/chat/completions'
LONG = {'messages': [{'role': 'user', 'content': 'Count upward from one, forever.'}],
        'stream': True, 'max_tokens': 30000, 'ignore_eos': True}
SHORT = {'messages': [{'role': 'user', 'content': 'Say hello.'}], 'max_tokens': 8}
# What llama-server's chat page sends with a question (its body's shape and
# its header), plus the long answer's two fields so it outlasts the grace.
PAGE = {**LONG, 'return_progress': True, 'timings_per_token': True}
PAGE_HEADERS = {'X-Conversation-Id': 'hold-demo'}
STEPS = ('preflight', 'build', 'start', 'group', 'lock', 'chat-header', 'one-place',
         'borrow-link', 'teardown', 'fedora-own-svrngs')
T0 = time.monotonic()


class Verdict(str, Enum):
    PASSED = 'passed'
    FAILED = 'failed'
    UNJUDGED = 'could-not-judge'
    MISSING = 'never-ran'


class Unjudged(Exception):
    """A step that could not reach the state its checks read."""


def now():
    return round(time.monotonic() - T0, 2)


def say(*words):
    print('·', *words, file=sys.stderr, flush=True)


def redact(text):
    """A link's secret taken out: a group's and a borrow link's token."""
    return re.sub(r'(svrngs://(?:join|borrow)/)[^?\s]+', r'\1<secret>', str(text))


def header(headers, name):
    """A header by its name in any case, as HTTP names are."""
    return {k.lower(): v for k, v in headers.items()}.get(name.lower())


def cancels(log_lines):
    """The task ids llama-server's log says it cancelled."""
    return {int(m.group(1)) for m in map(re.compile(r'cancel task, id_task = (\d+)').search, log_lines) if m}


def refused_using(answer, *words):
    """Whether `answer` is the door's lock refusal, saying each of `words`."""
    try:
        body = json.loads(answer.get('body') or '')
    except ValueError:
        body = {}
    said = body.get('error', '') if isinstance(body, dict) else ''
    return (answer.get('status') == 503 and body.get('kind') == 'using'
            and all(w in said for w in words))


class Step:
    def __init__(self, name, what):
        self.name, self.what, self.checks, self.readings = name, what, [], {}
        self.verdict, self.why = None, None

    def check(self, name, ok, **seen):
        verdict = Verdict.PASSED if ok else Verdict.FAILED
        self.checks.append({'check': name, 'verdict': verdict.value,
                            **{k: redact(v) if isinstance(v, str) else v for k, v in seen.items()}})
        say(f'{self.name}: {name}: {verdict.value}')
        return ok

    def read(self, **readings):
        self.readings.update({k: redact(v) if isinstance(v, str) else v for k, v in readings.items()})

    def close(self):
        if self.verdict is None:
            seen = {c['verdict'] for c in self.checks}
            self.verdict = (Verdict.FAILED if Verdict.FAILED.value in seen
                            else Verdict.UNJUDGED if Verdict.UNJUDGED.value in seen or not seen
                            else Verdict.PASSED)
            if not self.checks:
                self.why = self.why or 'no check was reached'

    def line(self):
        return {'step': self.name, 'verdict': self.verdict.value, 'what': self.what,
                'why': self.why, 'at': now(), 'checks': self.checks, 'readings': self.readings}


def answered(asked, guard):
    """`asked()`'s first answer of 200 within `guard` seconds, a hang guard; else None."""
    return wait_for(lambda: (lambda a: a if a.get('status') == 200 else None)(asked()), guard, 2)


def wait_for(pred, guard, every=0.5):
    """`pred()`'s first truthy value within `guard` seconds, a hang guard; else None."""
    end = time.monotonic() + guard
    while True:
        got = pred()
        if got:
            return got
        if time.monotonic() > end:
            return None
        time.sleep(every)


# --- This Mac ---------------------------------------------------------------

def run_local(args, timeout=120, cwd=None, env=None, log=None):
    """`args` run here: (exit code, output), output to `log` too if given."""
    try:
        done = sp.run(args, cwd=cwd, env=env, stdin=sp.DEVNULL, capture_output=True,
                      text=True, timeout=timeout)
    except sp.TimeoutExpired:
        raise Unjudged(f'{shlex.join(map(str, args))} still ran after {timeout} s (hang guard)')
    out = (done.stdout + done.stderr).strip()
    if log:
        Path(log).write_text(out + '\n')
    return done.returncode, out


def connect(origin, timeout):
    """A connection to a lend's address on this computer, and its Host."""
    at = urlsplit(origin)
    return http.client.HTTPConnection('127.0.0.1', at.port, timeout=timeout), at.netloc


def ask(origin, body, headers=None, timeout=60):
    """A program's one question at a lend's address: status, headers, body."""
    conn, host = connect(origin, timeout)
    try:
        conn.request('POST', CHAT, body=json.dumps(body),
                     headers={'Host': host, 'Content-Type': 'application/json', **(headers or {})})
        r = conn.getresponse()
        text = r.read().decode(errors='replace')
        return {'status': r.status, 'headers': {k.lower(): v for k, v in r.getheaders()},
                'body': text[:800]}
    except (OSError, http.client.HTTPException) as e:
        return {'status': None, 'error': f'{type(e).__name__}: {e}'}
    finally:
        conn.close()


class Stream:
    """Mei's long answer, read as it streams, on a thread of its own."""

    def __init__(self, origin, body, headers=None):
        self.bytes, self.status, self.done, self.ended, self.error = 0, None, False, None, None
        self.started, self.tail, self.sock = now(), b'', None
        threading.Thread(target=self._read, args=(origin, body, headers or {}), daemon=True).start()

    def _read(self, origin, body, headers):
        conn, host = connect(origin, 600)
        try:
            conn.request('POST', CHAT, body=json.dumps(body),
                         headers={'Host': host, 'Content-Type': 'application/json', **headers})
            self.sock = conn.sock
            r = conn.getresponse()
            self.status = r.status
            while chunk := r.read1(4096):
                self.bytes += len(chunk)
                self.tail = (self.tail + chunk)[-256:]
                self.done = self.done or b'[DONE]' in self.tail
        except (OSError, http.client.HTTPException) as e:
            self.error = f'{type(e).__name__}: {e}'[:300]
        self.ended = now()

    def close(self):
        """Mei goes: her side of the connection shut."""
        try:
            self.sock and self.sock.shutdown(2)
        except OSError:
            pass

    def seen(self):
        return {'status': self.status, 'bytes': self.bytes, 'ended_at': self.ended,
                'finished_answer': self.done, 'error': self.error}


def pid_on_port(port):
    _, out = run_local(['lsof', '-nP', '-t', f'-iTCP:{port}', '-sTCP:LISTEN'], timeout=20)
    return int(out.split()[0]) if out.split() and out.split()[0].isdigit() else None


def command_of(pid):
    _, out = run_local(['ps', '-o', 'command=', '-p', str(pid)], timeout=20)
    return out


def stop_pid(pid, marker):
    """`pid` stopped, only while its command still names `marker`: TERM, then KILL."""
    if marker not in command_of(pid):
        return f'{pid}: not ours or gone'
    os.kill(pid, signal.SIGTERM)
    if wait_for(lambda: marker not in command_of(pid), 10):
        return f'{pid}: stopped'
    os.kill(pid, signal.SIGKILL)
    return f'{pid}: killed' if wait_for(lambda: marker not in command_of(pid), 10) else f'{pid}: still running'


# --- The Fedora box ---------------------------------------------------------

class Remote:
    def __init__(self, host):
        self.ssh = ['ssh', '-o', 'BatchMode=yes', '-o', 'ConnectTimeout=10',
                    '-o', 'ServerAliveInterval=10', '-o', 'ServerAliveCountMax=6', host]
        self.host = host

    def run(self, cmd, timeout=120, stdin=None):
        """`cmd` in the remote shell, which expands $HOME: (exit code, output)."""
        try:
            done = sp.run(self.ssh + [cmd], input=stdin, capture_output=True, text=True,
                          timeout=timeout, stdin=None if stdin is not None else sp.DEVNULL)
        except sp.TimeoutExpired:
            raise Unjudged(f'ssh {self.host} {cmd!r} still ran after {timeout} s (hang guard)')
        return done.returncode, (done.stdout + done.stderr).strip()

    def tty(self, cmd, guard=120):
        """`cmd` at a terminal there, each question answered as the CLI asks it.

        svrngs asks only at a terminal (cli.rs `sends_said`, `said_yes`):
        piped, it shares the lend without letting apps send, which a borrow
        link needs. Each answer follows the words that ask it."""
        answers = (('Let apps send?', 'y'), ('Enter alone for none', ''),
                   ('Keep sharing', 'y'), ('Type y, then press Enter', 'y'))
        p = sp.Popen(self.ssh[:-1] + ['-tt', self.host, cmd], stdin=sp.PIPE, stdout=sp.PIPE,
                     stderr=sp.STDOUT)
        buf, mark, asked, end = b'', 0, [], time.monotonic() + guard
        while True:
            ready, _, _ = select.select([p.stdout], [], [], 0.5)
            chunk = os.read(p.stdout.fileno(), 4096) if ready else b''
            buf += chunk
            tail = buf[mark:].decode(errors='replace')
            for words, reply in answers:
                if words in tail and tail.rstrip().endswith(':'):
                    p.stdin.write(reply.encode() + b'\n')
                    p.stdin.flush()
                    mark = len(buf)
                    asked.append(words)
                    break
            if ready and not chunk:
                break
            if time.monotonic() > end:
                p.kill()
                raise Unjudged(f'{cmd!r} at a terminal still ran after {guard} s: {redact(buf[-300:])}')
        p.wait(timeout=30)
        return p.returncode, buf.decode(errors='replace').replace('\r\n', '\n').strip(), asked


# Stale demo state on the remote: each ~/.svrngs-hold-demo* svrngs still
# listening, llama-server on the port, any pid file's process, each only if
# its command line names the demo's tree or llama-server. `clear` stops them
# by pid and removes the dirs; `list` says them.
STALE_SH = r'''
mode=$1 port=$2 marker=$3 tmp=$4
held() { ss -Hltnp "sport = :$1" | grep -o 'pid=[0-9]*' | head -1 | cut -d= -f2; }
names() { tr '\0' ' ' < /proc/$1/cmdline 2>/dev/null; }
pids=""
for d in "$HOME"/.svrngs-hold-demo*; do
  [ -e "$d" ] || continue
  echo "dir $d"
  p=$(sed -n 's#^http://127.0.0.1:##p' "$d/api" 2>/dev/null)
  [ -n "$p" ] && pid=$(held "$p") && [ -n "$pid" ] && pids="$pids $pid"
done
pid=$(held "$port"); [ -n "$pid" ] && pids="$pids $pid"
for f in "$tmp"/*.pid; do [ -f "$f" ] && pids="$pids $(cat "$f")"; done
for pid in $pids; do
  cmd=$(names "$pid")
  case "$cmd" in *"$marker"*|*llama-server*) ;; *) [ -n "$cmd" ] && echo "not ours $pid: $cmd"; continue;; esac
  echo "process $pid: $cmd"
  if [ "$mode" = clear ]; then
    kill "$pid"; for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    kill -0 "$pid" 2>/dev/null && kill -9 "$pid"
  fi
done
if [ "$mode" = clear ]; then rm -rf "$HOME"/.svrngs-hold-demo "$HOME"/.svrngs-hold-demo-b "$tmp"/*.pid; fi
'''

# The commit, built at the remote tree: cloned from (or fetched into it
# from) the bundle sent, cr-sqlite from the remote's own svrngs checkout at
# the gitlink, then npm ci and the release build. bindgen finds stdarg.h
# only when told clang's own include folder.
BUILD_SH = r'''
set -eu
sha=$1 tree=$2 source=$3 tmp=$4
if [ -d "$tree/.git" ]; then
  [ -z "$(git -C "$tree" status --porcelain --untracked-files=no)" ] || { echo "$tree has changes of its own: commit or discard them there"; exit 2; }
  git -C "$tree" cat-file -e "$sha^{commit}" 2>/dev/null || git -C "$tree" fetch -q "$tmp/hold.bundle" HEAD
else
  mkdir -p "$(dirname "$tree")"
  git clone -q --no-checkout "$tmp/hold.bundle" "$tree"
fi
git -C "$tree" checkout -q --detach "$sha"
link=$(git -C "$tree" ls-tree HEAD vendor/cr-sqlite | awk '{print $3}')
sub=$tree/vendor/cr-sqlite mods=$source/.git/modules/vendor/cr-sqlite
if [ ! -e "$sub/.git" ]; then rm -rf "$sub"; git clone -q --no-checkout "$mods" "$sub"; fi
git -C "$sub" cat-file -e "$link^{commit}" 2>/dev/null || git -C "$sub" fetch -q "$mods"
git -C "$sub" checkout -q --detach "$link"
cd "$tree"
npm ci --prefix web
inc=$(ls -d /usr/lib/clang/*/include/stdarg.h | sort -V | tail -1); inc=${inc%/stdarg.h}
echo "bindgen include $inc"
unset CARGO_TARGET_DIR
CARGO_INCREMENTAL=0 BINDGEN_EXTRA_CLANG_ARGS="-I$inc" cargo build --release -p svrngs
echo "built $(git rev-parse HEAD)"
'''


# --- The run ----------------------------------------------------------------

class Run:
    def __init__(self, a):
        self.a, self.steps, self.made = a, [], set()
        self.fed = Remote(a.host)
        self.tree = Path(a.mac_tree).expanduser()
        self.bin = self.tree / 'target/release/svrngs'
        self.rtree = a.fedora_tree
        self.rbin = f'"{a.fedora_tree}/target/release/svrngs"'
        self.lin = f'SVRNGS_DIR="$HOME/{DIR_A}" {self.rbin}'
        self.marker = Path(a.mac_tree).name
        self.procs, self.folders = {}, {}
        self.sha = self.short = None
        self.origin = self.gid = self.gid_lin = self.node_bin = self.service_before = None

    # Verdicts --------------------------------------------------------------

    def verdict(self, name):
        return next((s.verdict for s in self.steps if s.name == name), None)

    def step(self, name, what, fn, needs=()):
        step = Step(name, what)
        blocked = [n for n in needs if self.verdict(n) != Verdict.PASSED]
        if blocked:
            step.verdict, step.why = Verdict.MISSING, f'needs {", ".join(blocked)}, which did not pass'
        else:
            say(f'{name}: {what}')
            try:
                fn(step)
            except Unjudged as e:
                step.checks.append({'check': 'reached its state', 'verdict': Verdict.UNJUDGED.value,
                                    'why': redact(e)})
            except Exception as e:  # the harness's own fault: said, never a pass
                step.checks.append({'check': 'harness', 'verdict': Verdict.UNJUDGED.value,
                                    'why': redact(f'{type(e).__name__}: {e}')})
            step.close()
        self.steps.append(step)
        print(json.dumps(step.line()), flush=True)

    # Helpers ---------------------------------------------------------------

    def mac(self, args, dir_name=DIR_A, timeout=120):
        env = {**os.environ, 'SVRNGS_DIR': str(Path.home() / dir_name)}
        env.pop('RUST_LOG', None)
        return run_local([str(self.bin), *args], timeout=timeout, env=env)

    def mac_json(self, route, dir_name=DIR_A, body=None):
        rc, out = self.mac(['ask', route, *([json.dumps(body)] if body else [])], dir_name)
        try:
            return rc, json.loads(out)
        except ValueError:
            return rc, out

    def lin_json(self, route):
        rc, out = self.fed.run(f'{self.lin} ask {shlex.quote(route)}')
        try:
            return rc, json.loads(out)
        except ValueError:
            return rc, out

    def lin_lend(self):
        _, lends = self.lin_json(f'/v1/lends?namespace={self.gid_lin}')
        lent = lends.get('lent', []) if isinstance(lends, dict) else []
        return next((l for l in lent if l.get('name') == LEND), None)

    def slots(self):
        rc, out = self.fed.run(f'curl -s -m 10 127.0.0.1:{self.a.llama_port}/slots')
        try:
            return [{'id': s['id'], 'task': s.get('id_task'), 'busy': s['is_processing'],
                     'decoded': (s.get('next_token') or [{}])[0].get('n_decoded')}
                    for s in json.loads(out)]
        except (ValueError, KeyError, TypeError):
            raise Unjudged(f'llama-server /slots did not read: {out[:200]}')

    def idle(self, step):
        """llama-server with no task decoding, before a step's stream starts."""
        held = wait_for(lambda: not any(s['busy'] for s in self.slots()), 90, 1)
        if not held:
            raise Unjudged('llama-server still decoded a task 90 s on (hang guard)')

    def log_lines(self):
        _, out = self.fed.run(f'cat {REMOTE_TMP}/llama.log')
        return out.splitlines()

    def mei_streams(self, step, body, headers=None):
        """Mei's long answer streaming, and the llama-server task decoding it."""
        self.idle(step)
        stream = Stream(self.origin, body, headers)
        busy = wait_for(lambda: stream.ended is None and stream.bytes > 2000
                        and [s for s in self.slots() if s['busy']], 120)
        if not busy:
            raise Unjudged(f'Mei\'s answer did not start streaming within 120 s: {stream.seen()}')
        step.read(mei_task=busy[0]['task'], streaming=stream.seen())
        return stream, busy[0]['task']

    def reset(self):
        """No hold left by a step before, whatever became of it."""
        self.fed.run(f'{self.lin} mine {LEND} --done')

    def done_holding(self, step):
        rc, out = self.fed.run(f'{self.lin} mine {LEND} --done')
        step.read(done=out)
        return rc == 0 and 'shared again' in out

    def share(self, step, *more):
        cmd = ' '.join([f'{self.lin} share {self.a.llama_port} --program llama-server --name {LEND}',
                        f'--group {shlex.quote(GROUP)}', *more])
        rc, out, asked = self.fed.tty(cmd)
        step.read(**{' '.join(['share', *more]): {'said': out, 'asked': asked}})
        return rc == 0

    # Steps -----------------------------------------------------------------

    def preflight(self, step):
        rc, sha = run_local(['git', 'rev-parse', '--verify', f'{self.a.commit}^{{commit}}'], cwd=ROOT)
        if not step.check('the commit names one', rc == 0, commit=self.a.commit, said=sha):
            return
        self.sha, self.short = sha, sha[:8]
        rc, out = self.fed.run('true', timeout=30)
        if not step.check(f'{self.a.host} answers over ssh', rc == 0, said=out):
            return
        rc, out = self.fed.run('systemctl --user is-active svrngs.service')
        self.service_before = out
        step.read(fedora_svrngs_service=out)
        rc, out = self.fed.run(f'test -x {self.a.llama} && test -f "{self.a.model}" && '
                               'ls -d /usr/lib/clang/*/include/stdarg.h && cargo --version && npm --version')
        step.check('llama-server, the model, clang and cargo are on the Fedora box', rc == 0, said=out)
        step.read(node=self.node())
        if self.a.clear_stale:
            step.read(cleared_fedora=self.stale('clear'), cleared_mac=self.clear_mac())
        out, local = self.stale('list'), [str(p) for p in Path.home().glob(f'{DIR_A}*')]
        step.check('no earlier run is left on either computer (else run again with --clear-stale)',
                   not out.strip() and not local, fedora=out, mac=local)
        _, out = self.fed.run(f'ls "$HOME/svrngs" 2>/dev/null')
        self.folders['fedora'] = set(out.splitlines())
        self.folders['mac'] = set(os.listdir(Path.home() / 'svrngs')) if (Path.home() / 'svrngs').is_dir() else set()

    def stale(self, mode):
        """What an earlier run left on the Fedora box (STALE_SH), or it cleared."""
        return self.fed.run(f'bash -s -- {mode} {self.a.llama_port} {Path(self.rtree).name} {REMOTE_TMP}',
                            stdin=STALE_SH)[1]

    def node(self):
        """`--node`, else `node` on the PATH, else the newest under ~/.nvm, of 24 or later."""
        tried = [self.a.node] if self.a.node else ['node'] + sorted(
            (str(p) for p in Path.home().glob('.nvm/versions/node/v*/bin/node')),
            key=lambda p: [int(n) for n in re.findall(r'\d+', p.split('/v')[-1])[:3]], reverse=True)
        for node in tried:
            try:
                rc, out = run_local([node, '--version'], timeout=20)
            except (OSError, Unjudged):
                continue
            if rc == 0 and int(re.findall(r'\d+', out)[0]) >= 24:
                self.node_bin = node
                return f'{node} {out}'
        return "none of 24 or later: the borrow-link step can't ask as svrngs's own client does"

    def clear_mac(self):
        said = []
        for d in Path.home().glob(f'{DIR_A}*'):
            port = urlsplit((d / 'api').read_text().strip()).port if (d / 'api').exists() else None
            pid = port and pid_on_port(port)
            if pid:
                said.append(stop_pid(pid, self.marker))
            run_local(['rm', '-rf', str(d)])
            said.append(f'removed {d}')
        return said

    def build(self, step):
        logs = self.a.logs
        if self.tree.exists():
            rc, common = run_local(['git', '-C', str(self.tree), 'rev-parse', '--path-format=absolute',
                                    '--git-common-dir'])
            _, ours = run_local(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=ROOT)
            _, dirty = run_local(['git', '-C', str(self.tree), 'status', '--porcelain', '--untracked-files=no'])
            if not step.check('the Mac tree there is a clean worktree of this checkout',
                              rc == 0 and common == ours and not dirty, tree=str(self.tree), said=dirty):
                return
            rc, out = run_local(['git', '-C', str(self.tree), 'checkout', '-q', '--detach', self.sha])
            if not step.check('the Mac tree checked out at the commit', rc == 0, said=out):
                return
        else:
            rc, out = run_local(['git', 'worktree', 'add', '--detach', str(self.tree), self.sha], cwd=ROOT)
            if not step.check('a worktree made at the commit', rc == 0, said=out):
                return
            self.made.add('mac-tree')
        rc, out = run_local(['git', '-C', str(self.tree), 'submodule', 'update', '--init'], timeout=600)
        step.check('its submodule checked out', rc == 0, said=out[-300:])
        rc, out = self.fed.run(f'git -C "{self.rtree}" cat-file -e {self.sha}^{{commit}}')
        if rc != 0:
            bundle = logs / 'hold.bundle'
            rc, out = run_local(['git', '-C', str(self.tree), 'bundle', 'create', str(bundle), 'HEAD'],
                                timeout=600)
            step.check('the commit bundled for the Fedora box', rc == 0, said=out[-300:])
            self.fed.run(f'mkdir -p {REMOTE_TMP}')
            rc, out = run_local(['scp', '-q', '-o', 'BatchMode=yes', str(bundle),
                                 f'{self.a.host}:{REMOTE_TMP}/hold.bundle'], timeout=1800)
            if not step.check('the bundle sent', rc == 0, said=out):
                return
        started = time.monotonic()
        with open(logs / 'build-fedora.log', 'w') as flog:
            remote = sp.Popen(self.fed.ssh + [f'mkdir -p {REMOTE_TMP} && bash -s -- {self.sha} '
                                              f'"{self.rtree}" "{self.a.fedora_source}" {REMOTE_TMP}'],
                              stdin=sp.PIPE, stdout=flog, stderr=sp.STDOUT, text=True)
            remote.stdin.write(BUILD_SH)
            remote.stdin.close()
            rc, out = run_local(['npm', 'ci', '--prefix', 'web'], cwd=self.tree, timeout=1800,
                                log=logs / 'npm-mac.log')
            step.check('npm ci on the Mac', rc == 0, said=out[-300:])
            env = {k: v for k, v in os.environ.items() if k != 'CARGO_TARGET_DIR'}
            env['CARGO_INCREMENTAL'] = '0'
            rc, out = run_local(['cargo', 'build', '--release', '-p', 'svrngs'], cwd=self.tree, env=env,
                                timeout=5400, log=logs / 'build-mac.log')
            step.check('svrngs built on the Mac', rc == 0 and self.bin.exists(), said=out[-400:])
            step.read(mac_build_s=round(time.monotonic() - started))
            try:
                remote.wait(timeout=5400)
            except sp.TimeoutExpired:
                remote.kill()
                raise Unjudged('the Fedora build still ran after 90 minutes (hang guard)')
        said = (logs / 'build-fedora.log').read_text()
        step.check('svrngs built on the Fedora box, at the commit', remote.returncode == 0 and
                   f'built {self.sha}' in said, said=said[-400:])
        step.read(both_built_s=round(time.monotonic() - started))
        _, head = run_local(['git', '-C', str(self.tree), 'rev-parse', 'HEAD'])
        step.check('the Mac tree is at the commit', head == self.sha, head=head)
        step.read(mac_version=self.mac(['version'])[1], fedora_version=self.fed.run(f'{self.rbin} version')[1])

    def start_local(self, name, dir_name):
        log = open(self.a.logs / f'{name}.log', 'w')
        env = {**os.environ, 'SVRNGS_DIR': str(Path.home() / dir_name), 'RUST_LOG': self.a.rust_log}
        self.procs[name] = sp.Popen([str(self.bin)], env=env, stdin=sp.DEVNULL, stdout=log,
                                    stderr=sp.STDOUT, start_new_session=True)
        self.made.add(f'mac-dir-{dir_name}')
        return wait_for(lambda: self.mac(['ask', '/v1/groups'], dir_name)[0] == 0, 60)

    def start(self, step):
        T, port = REMOTE_TMP, self.a.llama_port
        self.fed.run(f'mkdir -p {T} && rm -f {T}/*.log {T}/*.pid')
        rc, out = self.fed.run(
            f'cd; nohup {self.a.llama} -m "{self.a.model}" --port {port} --host 127.0.0.1 -np 2 '
            f'-c 131072 </dev/null >{T}/llama.log 2>&1 & echo $! >{T}/llama.pid; cat {T}/llama.pid')
        self.made.add('fedora-llama')
        step.read(llama_pid=out)
        up = wait_for(lambda: self.fed.run(f'curl -sf -m 5 127.0.0.1:{port}/health')[0] == 0, 180, 2)
        if not step.check('llama-server answers on the Fedora box', bool(up)):
            return
        rc, out = self.fed.run(
            f'cd; SVRNGS_DIR="$HOME/{DIR_A}" RUST_LOG={shlex.quote(self.a.rust_log)} nohup {self.rbin} '
            f'</dev/null >{T}/node.log 2>&1 & echo $! >{T}/node.pid; cat {T}/node.pid')
        self.made.add('fedora-node')
        step.read(lin_pid=out)
        up = wait_for(lambda: self.fed.run(f'{self.lin} ask /v1/groups')[0] == 0, 60, 1)
        step.check("Lin's svrngs runs on the Fedora box, in its own data dir", bool(up))
        step.check("the borrowing computer's svrngs runs on this Mac, in its own data dir",
                   bool(self.start_local('borrower', DIR_B)))

    def group(self, step):
        rc, out = self.fed.run(f'{self.lin} new {shlex.quote(GROUP)} --as {LIN}')
        link = next((w for w in reversed(out.split()) if w.startswith(('svrngs://', 'http'))), None)
        if not step.check('Lin makes Hold Demo', rc == 0 and link, said=out):
            return
        _, groups = self.lin_json('/v1/groups')
        self.gid_lin = next(g['id'] for g in groups['groups'] if g['name'] == GROUP)
        if not step.check('Lin lends llama-server to it as model, letting apps send', self.share(step)):
            return
        self.made.add(f'mac-dir-{DIR_A}')
        rc, out = self.mac(['join', link, '--as', MEI, '--no-run'], timeout=300)
        if not step.check('Mei joins it on this Mac', rc == 0, said=out):
            return
        if not step.check("Mei's svrngs runs on this Mac", bool(self.start_local('mei', DIR_A))):
            return
        _, groups = self.mac_json('/v1/groups')
        self.gid = next((g['id'] for g in groups['groups'] if g['name'] == GROUP), None)

        def lent():
            _, lends = self.mac_json(f'/v1/lends?namespace={self.gid}')
            lent = lends.get('lent', []) if isinstance(lends, dict) else []
            return next((l for l in lent if l.get('name') == LEND and l.get('person') == LIN), None)
        lend = wait_for(lent, 120, 2)
        if not step.check("Mei's svrngs lists Lin's model", bool(lend), group=self.gid):
            return
        self.origin = lend['origin']
        rc, out = self.mac(['ask', '/v1/play', json.dumps({'on': {'key': lend['key'], 'name': LEND}})])
        step.check('Mei turns Play on for it', rc == 0, said=out)
        answer = answered(lambda: ask(self.origin, SHORT), 120)
        step.check("a program of Mei's is answered at the model's address, by Play", bool(answer),
                   answer=answer)
        self.held_lend(step, 'lock', None)

    def held_lend(self, step, holds, limit):
        lend = self.lin_lend()
        return step.check(f"Lin's lend is held as a {holds}, its limit {limit}, still lent to Hold Demo",
                          bool(lend) and lend.get('holds') == holds and lend.get('limit') == limit
                          and self.gid_lin in lend.get('groups', []), lend=lend)

    def lock(self, step, body=LONG, headers=None):
        stream, task = self.mei_streams(step, body, headers)
        rc, out = self.fed.run(f'{self.lin} mine {LEND} --for 1m')
        held = now()
        step.check('Lin: `svrngs mine model --for 1m` pauses sharing', rc == 0 and 'Sharing is paused' in out,
                   said=out)
        answer = ask(self.origin, SHORT)
        step.check("Mei's new request is refused at once: 503 using, Retry-After, words naming Lin",
                   refused_using(answer, LIN) and header(answer.get('headers', {}), 'Retry-After') is not None,
                   answer=answer)
        rc, out = self.fed.run(f"curl -s -m 60 127.0.0.1:{self.a.llama_port}{CHAT} -H 'Content-Type: "
                               f"application/json' -d {shlex.quote(json.dumps(SHORT))}")
        step.check('Lin uses the model on the Fedora box meanwhile', rc == 0 and '"choices"' in out,
                   said=out[:300])
        step.check("Mei's open answer still streams after the hold began", stream.ended is None,
                   stream=stream.seen())
        cut = wait_for(lambda: stream.ended is not None, 4 * GRACE)
        step.read(cut_after_hold_s=None if stream.ended is None else round(stream.ended - held, 1))
        step.check("Mei's open answer is cut, unfinished", bool(cut) and not stream.done, stream=stream.seen())
        cancelled = wait_for(lambda: task in cancels(self.log_lines()), 20, 1)
        step.check(f"llama-server's log cancels Mei's task {task}", bool(cancelled),
                   cancelled=sorted(cancels(self.log_lines())))
        stream.close()
        return held

    def lock_step(self, step):
        self.reset()
        held = self.lock(step)
        after = answered(lambda: ask(self.origin, SHORT), 60 + 3 * GRACE)
        step.read(answered_after_hold_s=round(now() - held, 1))
        step.check("Mei is answered again once the minute is past, with nobody pressing anything",
                   bool(after), answer=after)
        self.held_lend(step, 'lock', None)

    def header_step(self, step):
        self.reset()
        self.lock(step, PAGE, PAGE_HEADERS)
        step.check("Lin's `svrngs mine model --done` shares it again", self.done_holding(step))
        after = answered(lambda: ask(self.origin, SHORT), 60)
        step.check('Mei is answered again', bool(after), answer=after)

    def place_step(self, step):
        self.reset()
        if not step.check('Lin lends it with --limit 2', self.share(step, '--limit', '2')):
            return
        # A place as GET /v1/lends says it: {"place": n}, n the places others
        # share (svrngs-node lend/mine.rs `Held::OnePlace`), 1 of a limit of 2.
        if not self.held_lend(step, {'place': 1}, 2):
            return
        stream, task = self.mei_streams(step, LONG)
        try:
            rc, out = self.fed.run(f'{self.lin} mine {LEND} --for 5m')
            held = now()
            step.check('Lin keeps one place: its words say so', rc == 0 and 'one place' in out, said=out)
            step.read(mei_new_request_while_held=ask(self.origin, SHORT))
            before = next((s for s in self.slots() if s['task'] == task), None)
            wait_for(lambda: now() > held + GRACE + 6, GRACE + 10)
            after = next((s for s in self.slots() if s['task'] == task), None)
            step.check("Mei's open answer still streams past the grace", stream.ended is None,
                       stream=stream.seen(), past_hold_s=round(now() - held, 1))
            step.check(f'llama-server still decodes her task {task}', bool(before and after and after['busy']
                       and (after['decoded'] or 0) > (before['decoded'] or 0)), before=before, after=after)
            step.check('llama-server cancelled none of it', task not in cancels(self.log_lines()))
            step.check("Lin's `svrngs mine model --done` shares it again", self.done_holding(step))
        finally:
            stream.close()

    def borrow(self, b):
        """The borrowing computer's program asks at the borrowed lend's address.

        A borrowed lend's library stands in no group there, so Play cannot
        open it (play.rs `turn`); a program reaches it as the person with
        svrngs's own client, apps/client/svrngs.mjs, its token's code made
        for its one connection (origin.rs `lent`, `Shown::Token`)."""
        code = ('const [lib, dir, url, body] = process.argv.slice(1);'
                'const { svrngs } = await import(lib);'
                'try { const r = await svrngs(dir).fetch(url, { method: "POST",'
                ' headers: { "content-type": "application/json" }, body });'
                ' const text = await r.text();'
                ' console.log(JSON.stringify({ status: r.status, headers: Object.fromEntries(r.headers),'
                ' body: text.slice(0, 800) }));'
                '} catch (e) { console.log(JSON.stringify({ status: null, error: e.message,'
                ' withheld: e.withheld ?? null })); }'
                'process.exit(0);')
        lib = (self.tree / 'apps/client/svrngs.mjs').as_uri()
        rc, out = run_local([self.node_bin, '--input-type=module', '-e', code, lib,
                             str(Path.home() / DIR_B), b, json.dumps(SHORT)], timeout=90)
        said = next((l for l in out.splitlines() if l.startswith('{"status"')), None)
        return json.loads(said) if said else {'status': None, 'error': out[-300:]}

    def borrow_step(self, step):
        if not self.node_bin:
            raise Unjudged('no Node of 24 or later on this Mac for apps/client/svrngs.mjs; pass --node')
        self.reset()
        if not step.check('Lin lends it with no limit again', self.share(step)):
            return
        if not self.held_lend(step, 'lock', None):
            return
        rc, out = self.fed.run(f'{self.lin} trust {LEND} --name {shlex.quote(CLUB)} --from {shlex.quote(LIBRARY)}')
        link = next((l for l in out.split() if l.startswith('svrngs://borrow/')), None)
        # cli.rs Said::Lent: "… can’t send to model yet, so its chat won’t answer them."
        if not step.check('Lin makes Film Club a link that lets it send', rc == 0 and link
                          and 'yet, so its chat' not in out, said=out):
            return
        rc, out = self.mac(['borrow', link], DIR_B)
        if not step.check('the borrowing computer keeps the link', rc == 0 and 'opens on this computer now' in out,
                          said=out):
            return
        root = Path.home() / DIR_B
        rc, rows = self.mac_json('/join', DIR_B)
        label = rows[0][0] if rc == 0 and isinstance(rows, list) and rows else None
        basis = '/join' if label else 'borrowed/'
        label = label or next((p.name for p in (root / 'borrowed').iterdir()
                               if not p.name.startswith('stopped-') and '.' not in p.name), None)
        port = urlsplit((root / 'api').read_text().strip()).port
        b = f'http://{label}.localhost:{port}{CHAT}'
        step.read(label_from=basis)
        first = answered(lambda: self.borrow(b), 90)
        if not step.check("a program on the borrowing computer is answered through the link", bool(first),
                          answer=first):
            return
        rc, out = self.fed.run(f'{self.lin} mine {LEND} --for 5m')
        step.check('Lin: `svrngs mine model --for 5m` pauses sharing', rc == 0 and 'Sharing is paused' in out,
                   said=out)
        answer = self.borrow(b)
        step.check('the borrower is refused: 503 using, "Your link still works."',
                   refused_using(answer, 'Your link still works.'), answer=answer)
        rc, out = self.mac(['borrow', link], DIR_B)
        step.check('the link is not marked stopped', rc == 0 and 'You had this link already' in out, said=out)
        step.check("Lin's `svrngs mine model --done` shares it again", self.done_holding(step))
        after = answered(lambda: self.borrow(b), 60)
        step.check('the same link is answered again, nothing pasted', bool(after), answer=after)

    def teardown(self, step):
        said = []
        for name, proc in self.procs.items():
            if proc.poll() is None:
                said.append(f'{name} {stop_pid(proc.pid, self.marker)}')
            step.check(f"this Mac's {name} svrngs is stopped", proc.poll() is not None, pid=proc.pid)
        if {'fedora-llama', 'fedora-node'} & self.made:
            rc, out = self.fed.run(
                f'for f in {REMOTE_TMP}/node.pid {REMOTE_TMP}/llama.pid; do [ -f "$f" ] || continue; '
                'pid=$(cat "$f"); cmd=$(tr "\\0" " " </proc/$pid/cmdline 2>/dev/null); '
                f'case "$cmd" in *{Path(self.rtree).name}*|*llama-server*) kill "$pid";; esac; done; '
                f'for f in {REMOTE_TMP}/node.pid {REMOTE_TMP}/llama.pid; do [ -f "$f" ] || continue; '
                'pid=$(cat "$f"); for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$pid" 2>/dev/null || break; '
                'sleep 1; done; kill -0 "$pid" 2>/dev/null && kill -9 "$pid"; rm -f "$f"; done; true')
            said.append(out)
            run_local(['scp', '-q', '-o', 'BatchMode=yes', f'{self.a.host}:{REMOTE_TMP}/*.log',
                       str(self.a.logs)], timeout=300)
            _, left = self.fed.run(f'bash -s -- list {self.a.llama_port} {Path(self.rtree).name} '
                                   f'{REMOTE_TMP}', stdin=STALE_SH)
            seen = self.folders.get('fedora')
            new = set(self.fed.run('ls "$HOME/svrngs" 2>/dev/null')[1].splitlines()) - (seen or set())
            for f in sorted(n for n in new if n.startswith(GROUP) and seen is not None):
                self.fed.run(f'rm -rf "$HOME/svrngs/"{shlex.quote(f)}')
            self.fed.run(f'rm -rf "$HOME/{DIR_A}" "$HOME/{DIR_B}"')
            _, gone = self.fed.run(f'ls -d "$HOME"/{DIR_A}* 2>/dev/null')
            step.check("the Fedora box's demo svrngs and llama-server are stopped",
                       'process' not in left, left=left)
            step.check("the Fedora box's demo data dirs and Hold Demo's folder are gone", not gone, left=gone)
        for d in (DIR_A, DIR_B):
            if f'mac-dir-{d}' in self.made:
                run_local(['rm', '-rf', str(Path.home() / d)])
                step.check(f'this Mac\'s ~/{d} is gone', not (Path.home() / d).exists())
        home = Path.home() / 'svrngs'
        seen = self.folders.get('mac')
        for f in sorted(set(os.listdir(home)) - seen if home.is_dir() and seen is not None else ()):
            if f.startswith(GROUP):
                run_local(['rm', '-rf', str(home / f)])
                said.append(f'removed ~/svrngs/{f}')
        if 'mac-tree' in self.made:
            rc, out = run_local(['git', 'worktree', 'remove', '--force', str(self.tree)], cwd=ROOT, timeout=600)
            step.check('the worktree this run made is removed', rc == 0 and not self.tree.exists(), said=out)
        if not step.checks:
            step.check('nothing this run started is left', True)
        step.read(said=said, logs=str(self.a.logs))

    def service(self, step):
        rc, out = self.fed.run('systemctl --user is-active svrngs.service')
        before = self.service_before
        if before != 'active':
            raise Unjudged(f"the Fedora box's own svrngs.service was {before!r} before the run")
        step.check("the Fedora box's own svrngs.service is still active", out == 'active', said=out)

    # The whole run ---------------------------------------------------------

    def play(self):
        try:
            self.step('preflight', 'both computers ready, nothing of an earlier run left', self.preflight)
            self.step('build', 'svrngs built from the commit on this Mac and the Fedora box', self.build,
                      ('preflight',))
            self.step('start', "llama-server, Lin's svrngs and the borrowing computer's, each its own",
                      self.start, ('build',))
            self.step('group', 'Lin lends model to Hold Demo; Mei joins and opens it with Play', self.group,
                      ('start',))
            ready = ('group',)
            self.step('lock', "Lin uses it whole: Mei refused at once, her open answer cut after the grace",
                      self.lock_step, ready)
            self.step('chat-header', "the same, Mei's answer asked as llama-server's chat page asks it",
                      self.header_step, ready)
            self.step('one-place', 'with a limit of 2 Lin keeps one place, and nothing of Mei\'s is cut',
                      self.place_step, ready)
            self.step('borrow-link', "a borrow link waits while Lin uses it, and the same link opens after",
                      self.borrow_step, ready)
        finally:
            self.step('teardown', 'what this run started stopped, by pid, and its data removed', self.teardown)
            self.step('fedora-own-svrngs', "the Fedora box's own svrngs untouched", self.service)
            for name in STEPS:
                if self.verdict(name) is None:
                    step = Step(name, '')
                    step.verdict, step.why = Verdict.MISSING, 'the run stopped before it finished'
                    self.steps.append(step)
                    print(json.dumps(step.line()), flush=True)
            self.record()
        return all(s.verdict == Verdict.PASSED for s in self.steps)

    def record(self):
        date = datetime.now(timezone.utc).strftime('%Y-%m-%d')
        out = Path(self.a.out) if self.a.out else HERE / f'{date}-{self.short or "unresolved"}'
        out.mkdir(parents=True, exist_ok=True)
        order = {n: i for i, n in enumerate(STEPS)}
        steps = sorted((s.line() for s in self.steps), key=lambda s: order.get(s['step'], 99))
        result = {'demo': 'lender-hold', 'date': date, 'commit': self.sha, 'asked': self.a.commit,
                  'mac': 'this Mac (Mei; the borrowing computer)', 'fedora': self.a.host + ' (Lin)',
                  'model': self.a.model, 'grace_s': GRACE, 'steps': steps,
                  'note': 'An automated engineering run with no people in it. One run is not a rate.'}
        (out / 'result.json').write_text(json.dumps(result, indent=1, ensure_ascii=False) + '\n')
        rows = [f'| {s["step"]} | {s["verdict"]} | {s["what"] or s["why"] or ""} |' for s in steps]
        missed = [f'- **{s["step"]}**: {c["check"]} ({c["verdict"]}){": " + c["why"] if c.get("why") else ""}'
                  for s in steps for c in s['checks'] if c['verdict'] != Verdict.PASSED.value]
        missed += [f'- **{s["step"]}**: never ran, {s["why"]}' for s in steps if s['verdict'] == 'never-ran']
        (out / 'README.md').write_text('\n'.join([
            f'# The lender\'s hold across two computers, {date}', '',
            f'Commit `{self.sha}`, run with `sh demo/runs/lender-hold/run.sh {self.a.commit}`: this Mac',
            f'is Mei and a computer that borrows by a link; `{self.a.host}` is Lin, lending',
            'llama-server. The run of show is [demo/lender-hold.md](../../../lender-hold.md); each',
            "step's checks and readings are in [result.json](result.json).", '',
            '| Step | Verdict | What it shows |', '|---|---|---|', *rows, '',
            *(['What did not pass:', '', *missed, ''] if missed else []),
            'An automated engineering run with no people in it. One run is not a rate.', '']))
        say(f'recorded {out}')


def self_test():
    """The pure helpers against planted inputs: each must also fail."""
    log = ['0.59.048 W srv          stop: cancel task, id_task = 2',
           '0.59.053 I slot      release: id  1 | task 2 | stop processing']
    using = {'status': 503, 'headers': {'retry-after': '58'},
             'body': json.dumps({'kind': 'using', 'error': 'Lin is using model now. Your link still works.'})}
    cases = [
        ('Retry-After found in any case', header({'retry-after': '1'}, 'Retry-After') == '1'),
        ('plant: a header absent is absent', header({'content-type': 'x'}, 'Retry-After') is None),
        ("Mei's task cancelled", 2 in cancels(log)),
        ('plant: a log with no cancel has none', cancels(log[1:]) == set()),
        ('the lock refusal read', refused_using(using, 'Lin', 'Your link still works.')),
        ('plant: a 200 is no refusal', not refused_using({**using, 'status': 200}, 'Lin')),
        ('plant: words missing', not refused_using(using, 'Ana')),
        ('a link redacted', redact('x svrngs://borrow/abc123?lend=model') == 'x svrngs://borrow/<secret>?lend=model'),
    ]
    empty, failing = Step('e', ''), Step('f', '')
    empty.close()
    failing.check('a', True)
    failing.check('b', False)
    failing.close()
    cases += [('plant: a step with no check is could-not-judge', empty.verdict == Verdict.UNJUDGED),
              ('plant: one failed check fails the step', failing.verdict == Verdict.FAILED)]
    for name, ok in cases:
        print(json.dumps({'self_test': name, 'verdict': 'passed' if ok else 'failed'}))
    return all(ok for _, ok in cases)


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('commit', nargs='?', help='the svrngs commit to build and run, on both computers')
    p.add_argument('--host', default='alexbryan@fedora', help='the Fedora box, as ssh reaches it')
    p.add_argument('--model', default='$HOME/.cache/llama.cpp/Qwen_Qwen2.5-0.5B-Instruct-GGUF_qwen2.5-0.5b-instruct-q4_k_m.gguf',
                   help="the model's path on the Fedora box, as its shell reads it")
    p.add_argument('--llama', default='/usr/bin/llama-server', help="llama-server's path on the Fedora box")
    p.add_argument('--llama-port', type=int, default=18181)
    p.add_argument('--mac-tree', default='~/dev/svrngs-hold-demo', help='the worktree built on this Mac')
    p.add_argument('--fedora-tree', default='$HOME/dev/svrngs-hold-demo', help='the clone built on the Fedora box')
    p.add_argument('--fedora-source', default='$HOME/dev/svrngs',
                   help="the Fedora box's own svrngs checkout, whose cr-sqlite the clone takes")
    p.add_argument('--node', help='a Node of 24 or later, for apps/client/svrngs.mjs')
    p.add_argument('--rust-log', default=RUST_LOG, help="each demo svrngs's RUST_LOG")
    p.add_argument('--logs', help='where logs go (default: a folder under the temp dir)')
    p.add_argument('--out', help='the record folder (default: demo/runs/lender-hold/<date>-<commit>)')
    p.add_argument('--clear-stale', action='store_true',
                   help="stop, by pid, what an earlier run left listening, and remove its data dirs")
    p.add_argument('--self-test', action='store_true', help='the helpers against planted inputs, offline')
    a = p.parse_args()
    if a.self_test:
        sys.exit(0 if self_test() else 1)
    if not a.commit:
        p.error('name the commit: sh demo/runs/lender-hold/run.sh <commit>')
    stamp = datetime.now().strftime('%Y%m%d-%H%M%S')
    a.logs = Path(a.logs or Path(tempfile.gettempdir()) / f'svrngs-hold-demo-{stamp}')
    a.logs.mkdir(parents=True, exist_ok=True)
    say(f'logs: {a.logs}')
    sys.exit(0 if Run(a).play() else 1)


if __name__ == '__main__':
    main()

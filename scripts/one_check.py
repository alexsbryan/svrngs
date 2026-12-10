#!/usr/bin/env python3
"""One check a checkout at a time (docs/CHECKS.md, "One check a checkout").

`take <pid>`: lock target/check.lock, which check.sh holds open as fd 9, so the
lock is check.sh's until it and all that keeps fd 9 end; its pid and start go in
the file. `free`: whether no check holds it, asked and let go at once. Held:
the refusal, and exit 1, at once.
"""
import fcntl
import os
import sys
import time

LOCK = "target/check.lock"


def refusal(fd):
    pid, since = (os.pread(fd, 100, 0).decode(errors="replace").split() + ["?", "?"])[:2]
    said = f"never-ran  check: another check is running in this checkout (pid {pid}, since {since})"
    try:
        os.kill(int(pid), 0)
    except (ValueError, ProcessLookupError):  # an orphan of its kept fd 9 holds it: check.sh closes it for each step
        said += f", which has ended, but a program it started holds {LOCK}: lsof {LOCK} names it"
    except PermissionError:
        pass
    return said + ": wait for it, or run in another worktree"


def main(mode, pid=None):
    os.makedirs("target", exist_ok=True)
    fd = 9 if mode == "take" else os.open(LOCK, os.O_RDWR | os.O_CREAT)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print(refusal(fd))
        return 1
    except OSError as e:  # a file system that locks nothing: said, never run unlocked
        print(f"never-ran  check: {LOCK} could not be locked ({e}), so no check runs beside another unseen")
        return 1
    if mode == "take":
        os.ftruncate(fd, 0)
        os.pwrite(fd, f"{pid} {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}\n".encode(), 0)
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))

#!/bin/sh
# A stand-in `podman` for tests/rules.rs, linked as `podman` on the PATH
# the command is given: it knows one pod, `recipes`, and is asked nothing
# else. Checked in and not written by the test, as tests/systemctl.sh is.
[ "$1 $2" = "pod exists" ] || { echo "unexpected: $*" >&2; exit 125; }
[ "$3" = recipes ]

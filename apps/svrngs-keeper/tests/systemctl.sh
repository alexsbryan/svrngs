#!/bin/sh
# A stand-in `systemctl` for src/runtime/tests.rs: the user manager as a
# start of a pod asks it, the slice's weight and a reload. A test reaches
# it through a link named `systemctl` in a folder of its own, which holds
# that test's manager: `units/kept.slice` is the slice's file, `read` what
# the manager last read of it (none: no weight is set), `deaf` a manager
# that reads nothing again, and `systemctl.log` every call.
#
# A file here and not one the tests write: a test that writes a script and
# runs it beside others that start programs can be refused on Linux
# (ETXTBSY), since a program being started elsewhere may briefly hold the
# script open for writing. tests/kept.rs serializes its own for that.
here=$(dirname "$0")
echo "$*" >> "$here/systemctl.log"
case "$2" in
  daemon-reload)
    [ -e "$here/deaf" ] ||
      grep '^CPUWeight=' "$here/units/kept.slice" > "$here/read" 2>/dev/null ||
      rm -f "$here/read"
    ;;
  show)
    if [ -s "$here/read" ]; then cat "$here/read"; else echo 'CPUWeight=[not set]'; fi
    ;;
esac
exit 0

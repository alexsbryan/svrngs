#!/bin/sh
# The lender's hold across this Mac and the Fedora box, from one commit:
#   sh demo/runs/lender-hold/run.sh <commit> [--clear-stale] [run.py's other flags]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
exec python3 -I "$here/run.py" "$@"

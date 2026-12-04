#!/usr/bin/env bash
# Run CadQuery scripts (examples/py/) with the CadQuery venv. They import each other and write
# examples/step/*.step wherever they are run from. usage: cq.sh bracket.py [bracket_assembly.py ...]
set -eu
py="${CQ_PYTHON:-/home/r/test/.venv-cq/bin/python}"
here=$(cd "$(dirname "$0")" && pwd)
dir="$here/../../../../examples/py"
for s in "$@"; do echo "== $s"; "$py" "$dir/$(basename "$s")"; done

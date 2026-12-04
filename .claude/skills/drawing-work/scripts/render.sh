#!/usr/bin/env bash
# Render stepdraw drawings, print their warnings, screenshot each sheet.
# Run from the project folder (examples/).
# usage: render.sh [-o shots_dir] [json/drawing.json ...]    (default: every json/*.json)
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
bin="$root/target/release/stepdraw"
cfg="$root/config.json"
out="${TMPDIR:-/tmp}/stepdraw-shots"
if [ "${1:-}" = "-o" ]; then out=$2; shift 2; fi
mkdir -p "$out"
[ $# -eq 0 ] && set -- json/*.json
for f in "$@"; do
  name=$(basename "$f" .json)
  log=$("$bin" "$f" -c "$cfg" 2>&1)
  svg=$(printf '%s\n' "$log" | sed -n 's/^wrote //p' | tail -1)
  printf '%s\n' "$log" | grep -v -e '^wrote ' -e ' faces, .* edges, ' | sed "s/^/$name: /"
  if [ -n "$svg" ]; then
    case $svg in /*) ;; *) svg="$PWD/$svg" ;; esac
    rm -f "$out/$name.png"
    # Chrome keeps a socket in $TMPDIR, which must be a short path
    TMPDIR=/tmp google-chrome --headless=new --disable-gpu --hide-scrollbars --screenshot="$out/$name.png" \
      --window-size=1680,1188 "file://$svg" > /dev/null 2>&1
    if [ -s "$out/$name.png" ]; then echo "$name: $out/$name.png"; else echo "$name: screenshot FAILED (run google-chrome by hand to see why)"; fi
  fi
done

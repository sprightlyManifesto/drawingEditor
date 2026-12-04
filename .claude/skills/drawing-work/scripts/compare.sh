#!/usr/bin/env bash
# Before/after check for renderer changes. Run from examples/.
#   compare.sh save    render every drawing into the baseline folder (do this before the change)
#   compare.sh check   render again and list the drawings whose SVG differs from the baseline
# The baseline folder is $COMPARE_DIR, default $TMPDIR/stepdraw-compare.
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
bin="$root/target/release/stepdraw"
cfg="$root/config.json"
dir="${COMPARE_DIR:-${TMPDIR:-/tmp}/stepdraw-compare}"
mode=${1:-}
case $mode in save) sub=before ;; check) sub=after ;; *) echo "usage: compare.sh save|check" >&2; exit 2 ;; esac
rm -rf "$dir/$sub"; mkdir -p "$dir/$sub"
for f in json/*.json; do
  n=$(basename "$f" .json)
  "$bin" "$f" -o "$dir/$sub/$n.svg" -c "$cfg" 2>&1 | grep '^warning' | sed "s/^/$n: /" > "$dir/$sub/$n.warn"
done
if [ "$mode" = check ]; then
  for f in "$dir"/after/*.svg; do
    n=$(basename "$f" .svg)
    if [ ! -f "$dir/before/$n.svg" ]; then echo "$n: new (no baseline)"
    elif ! cmp -s "$f" "$dir/before/$n.svg"; then echo "$n: SVG differs"; fi
    diff -q "$dir/before/$n.warn" "$dir/after/$n.warn" > /dev/null 2>&1 || { echo "$n: warnings changed:"; diff "$dir/before/$n.warn" "$dir/after/$n.warn" | sed 's/^/    /'; }
  done
  echo "(compared with $dir/before)"
else
  echo "baseline saved in $dir/before"
fi

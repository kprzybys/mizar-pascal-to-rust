#!/bin/bash
# Compare two run_mml.sh outputs file by file (console logs *.out excluded).
# Usage: compare_runs.sh RUN_A RUN_B
# Prints differing/missing files; exit 0 iff identical.
set -eu
export LC_ALL=C
A=$1/art
B=$2/art

list() { (cd "$1" && find . -type f ! -name '*.out' | sort); }

diff <(list "$A") <(list "$B") > /dev/null || {
  echo "FILE SETS DIFFER:"; diff <(list "$A") <(list "$B") | head -50
}

n=0
while read -r f; do
  [ -f "$B/$f" ] || continue
  if ! cmp -s "$A/$f" "$B/$f"; then
    echo "DIFF $f"; n=$((n + 1))
  fi
done < <(list "$A")

total=$(list "$A" | wc -l)
echo "compared=$total differing=$n"
[ "$n" -eq 0 ] && diff <(list "$A") <(list "$B") > /dev/null

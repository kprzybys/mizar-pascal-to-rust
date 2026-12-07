#!/bin/bash
# Verify every MML article with our build, each in its own directory.
# Usage: run_mml.sh OUTDIR [JOBS]
#   OUTDIR  - created; per-article dirs + results.tsv
#   JOBS    - parallel jobs; default = free cores (nproc - load average)
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -eu
export LC_ALL=C

REPO=${REPO:-/home/karol/mizar-refactor}
WORK=$REPO/work
BIN=${BIN:-$REPO/bin}
export MIZFILES=$WORK/mizfiles
OUT=$1
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

if [ $# -ge 2 ]; then
  JOBS=$2
else
  LOAD=$(cut -d' ' -f1 /proc/loadavg | cut -d. -f1)
  JOBS=$(( $(nproc) - LOAD - 1 ))
  [ "$JOBS" -lt 1 ] && JOBS=1
fi
echo "jobs=$JOBS out=$OUT" >&2

one() {
  a=$1
  d=$OUT/art/$a
  mkdir -p "$d"
  cp "$MIZFILES/mml/$a.miz" "$d/"
  cd "$d"
  start=$(date +%s.%N)
  timeout 3600 "$BIN/makeenv" "$a" >makeenv.out 2>&1; me=$?
  ve=-
  if [ "$me" = 0 ]; then
    timeout 3600 "$BIN/verifier" -q "$a" >verifier.out 2>&1; ve=$?
  fi
  end=$(date +%s.%N)
  errs=$(cat "$a.err" 2>/dev/null | wc -l)
  printf '%s\t%s\t%s\t%s\t%.2f\n' "$a" "$me" "$ve" "$errs" "$(echo "$end - $start" | bc)"
}
export -f one
export OUT BIN

# mml.lar lists articles in dependency order; keep only those with a .miz
grep -v '^ *$' "$MIZFILES/mml.lar" | while read -r a; do
  [ -f "$MIZFILES/mml/$a.miz" ] && echo "$a"
done | head -n "${LIMIT:-100000}" > "$OUT/articles.txt"

printf 'article\tmakeenv\tverifier\terrlines\tseconds\n' > "$OUT/results.tsv"
xargs -P "$JOBS" -I{} bash -c 'one "$@"' _ {} < "$OUT/articles.txt" >> "$OUT/results.tsv.tmp"
sort "$OUT/results.tsv.tmp" >> "$OUT/results.tsv"
rm "$OUT/results.tsv.tmp"

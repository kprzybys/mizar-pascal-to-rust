#!/bin/bash
# Runs chktest (checker golden master, tests/chktest) on MML articles.
# Usage: run_chktest.sh OUTDIR [JOBS]
# Environment:
#   MIZFILES  Mizar library (required)
#   CHKTEST   chktest binary (required)
#   BIN       directory with makeenv (default: <repo>/bin)
#   LIMIT     only the first N articles of mml.lar
#   ARTICLES  file with article names, instead of mml.lar
#   REFRUN    earlier run's OUTDIR (the baseline); per-article time limit
#             becomes max(60, 10 x its time there), instead of 7200 s,
#             and the articles run longest first
#   EXCLUDE   file of articles to skip (default: chktest_exclude.txt next
#             to this script; '#' starts a comment)
#   RUNNER    xargs (default; JOBS processes, default: free cores) or pueue
#             (one task per article in the pueue queue), see run_each.sh
# Output: OUTDIR/keep/<article>.chk and .err, OUTDIR/results.tsv
#   (article, makeenv rc, chktest rc, .err lines, seconds).
#   chktest rc 124 means the time limit was hit.
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)

# One article: run_chktest.sh --one ARTICLE, with OUT, BIN, CHKTEST,
# MIZFILES and REFRUN in the environment.
one() {
  a=$1
  d=$OUT/tmp/$a
  mkdir -p "$d"
  cp "$MIZFILES/mml/$a.miz" "$d/"
  cd "$d"
  start=$(date +%s%N)
  me=0
  timeout 7200 "$BIN/makeenv" "$a" >makeenv.out 2>&1 || me=$?
  ce=-
  limit=7200
  if [ -n "${REFRUN:-}" ]; then
    ref=$(awk -F'\t' -v a="$a" '$1 == a { print int($5) }' "$REFRUN/results.tsv")
    limit=$(( ${ref:-720} * 10 ))
    [ "$limit" -lt 60 ] && limit=60
  fi
  if [ "$me" = 0 ]; then
    ce=0
    timeout "$limit" "$CHKTEST" -q "$a" >chktest.out 2>&1 || ce=$?
    cp "$a.chk" "$a.err" "$OUT/keep/" 2>/dev/null || true
  fi
  end=$(date +%s%N)
  errs=$(cat "$a.err" 2>/dev/null | wc -l)
  printf '%s\t%s\t%s\t%s\t%d.%02d\n' "$a" "$me" "$ce" "$errs" \
    $(( (end - start) / 1000000000 )) $(( (end - start) / 10000000 % 100 )) \
    > "$OUT/res/$a.tsv"
  cd "$OUT"
  rm -rf "$d"
}

if [ "${1:-}" = "--one" ]; then
  one "$2"
  exit 0
fi

: "${MIZFILES:?MIZFILES must be set}"
: "${CHKTEST:?CHKTEST must be set}"
BIN=${BIN:-$ROOT/bin}
EXCLUDE=${EXCLUDE:-$ROOT/tests/mml/chktest_exclude.txt}
OUT=$1
mkdir -p "$OUT/keep" "$OUT/tmp" "$OUT/res"
OUT=$(cd "$OUT" && pwd)
if [ -n "${REFRUN:-}" ]; then REFRUN=$(cd "$REFRUN" && pwd); fi
if [ $# -ge 2 ]; then export JOBS=$2; fi
export OUT BIN CHKTEST MIZFILES REFRUN
echo "out=$OUT" >&2

sed -e 's/#.*//' -e 's/[[:space:]]//g' -e '/^$/d' "$EXCLUDE" > "$OUT/excluded.txt"

if [ -n "${ARTICLES:-}" ]; then
  cat "$ARTICLES"
else
  grep -v '^ *$' "$MIZFILES/mml.lar"
fi | while read -r a; do
  [ -f "$MIZFILES/mml/$a.miz" ] && ! grep -qx "$a" "$OUT/excluded.txt" && echo "$a"
done | head -n "${LIMIT:-1000000}" > "$OUT/articles.txt"

# With a baseline, start the longest articles first, so that no long article
# is left running alone at the end; an article new to the baseline counts 720 s.
if [ -n "${REFRUN:-}" ]; then
  awk -F'\t' 'NR == FNR { t[$1] = $5; next }
              { print ($1 in t ? t[$1] : 720) "\t" $1 }' \
    "$REFRUN/results.tsv" "$OUT/articles.txt" | sort -s -g -r -k1,1 | cut -f2
else
  cat "$OUT/articles.txt"
fi > "$OUT/order.txt"

rc=0
"$ROOT/tests/mml/run_each.sh" chktest "$OUT/order.txt" "$SELF" --one || rc=$?
cat "$OUT"/res/*.tsv 2>/dev/null | sort > "$OUT/results.tsv"
rmdir "$OUT/tmp" 2>/dev/null || true
exit "$rc"

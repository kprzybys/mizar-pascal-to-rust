#!/bin/bash
# Verifier golden master: runs makeenv and the verifier on MML articles and
# records the SHA-256 of every file they leave (console logs *.out excluded)
# instead of keeping the files. Compare two runs with compare_verifier.sh.
# Usage: run_verifier.sh OUTDIR [JOBS]
#        run_verifier.sh --sums ARTICLEDIR   (manifest of an existing
#                                             article directory, to stdout)
# Environment:
#   MIZFILES  Mizar library (required)
#   BIN       directory with makeenv and verifier (default: <repo>/bin)
#   LIMIT     only the first N articles of mml.lar
#   ARTICLES  file with article names, instead of mml.lar
#   RUNNER    xargs (default; JOBS processes, default: free cores) or pueue
#             (one task per article in the pueue queue), see run_each.sh
# Output: OUTDIR/sums/<article>.sha256 and OUTDIR/results.tsv
#   (article, makeenv rc, verifier rc, .err lines, seconds).
# The output files contain the absolute MIZFILES path: compare runs made
# with the same MIZFILES.
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)

sums() {
  (cd "$1" && find . -type f ! -name '*.out' -print0 | sort -z | xargs -0 -r sha256sum)
}

# One article: run_verifier.sh --one ARTICLE, with OUT, BIN and MIZFILES in
# the environment.
one() {
  a=$1
  d=$OUT/tmp/$a
  rm -rf "$d"
  mkdir -p "$d"
  cp "$MIZFILES/mml/$a.miz" "$d/"
  cd "$d"
  start=$(date +%s%N)
  me=0
  timeout 3600 "$BIN/makeenv" "$a" >makeenv.out 2>&1 || me=$?
  ve=-
  if [ "$me" = 0 ]; then
    ve=0
    timeout 3600 "$BIN/verifier" -q "$a" >verifier.out 2>&1 || ve=$?
  fi
  end=$(date +%s%N)
  errs=$(cat "$a.err" 2>/dev/null | wc -l)
  sums "$d" > "$OUT/sums/$a.sha256"
  printf '%s\t%s\t%s\t%s\t%d.%02d\n' "$a" "$me" "$ve" "$errs" \
    $(( (end - start) / 1000000000 )) $(( (end - start) / 10000000 % 100 )) \
    > "$OUT/res/$a.tsv"
  cd "$OUT"
  rm -rf "$d"
}

case "${1:-}" in
  --one) one "$2"; exit 0 ;;
  --sums) sums "$2"; exit 0 ;;
esac

: "${MIZFILES:?MIZFILES must be set}"
BIN=${BIN:-$ROOT/bin}
OUT=$1
mkdir -p "$OUT/sums" "$OUT/tmp" "$OUT/res"
OUT=$(cd "$OUT" && pwd)
if [ $# -ge 2 ]; then export JOBS=$2; fi
export OUT BIN MIZFILES
echo "out=$OUT" >&2

if [ -n "${ARTICLES:-}" ]; then
  cat "$ARTICLES"
else
  grep -v '^ *$' "$MIZFILES/mml.lar"
fi | while read -r a; do
  [ -f "$MIZFILES/mml/$a.miz" ] && echo "$a"
done | head -n "${LIMIT:-1000000}" > "$OUT/articles.txt"

rc=0
"$ROOT/tests/mml/run_each.sh" verifier "$OUT/articles.txt" "$SELF" --one || rc=$?
cat "$OUT"/res/*.tsv 2>/dev/null | sort > "$OUT/results.tsv"
rmdir "$OUT/tmp" 2>/dev/null || true
exit "$rc"

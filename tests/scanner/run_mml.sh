#!/bin/bash
# Scanner golden master over the MML, in two phases:
#   run_mml.sh prepare INPUTS   runs makeenv on every article and keeps what
#                               the scanner reads: INPUTS/<a>.miz, .dct, .prf
#   run_mml.sh scan INPUTS OUT  scans every prepared article with SCANDRV and
#                               writes OUT/<a>.sha256 (of the token stream,
#                               errors, exit code and .idx) and OUT/counts.tsv
# Compare two scan outputs with diff -r.
# Environment:
#   MIZFILES  Mizar library (required)
#   BIN       directory with makeenv (prepare; default: <repo>/bin)
#   SCANDRV   the scanner driver (scan; scandrv built from scandrv.dpr)
#   ARTICLES  file with article names, instead of mml.lar (prepare)
#   RUNNER, PUEUE_WINDOW, JOBS   how prepare runs makeenv, see run_each.sh
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)

prepare_one() {
  a=$1
  d=$INPUTS/tmp/$a
  rm -rf "$d"
  mkdir -p "$d"
  cp "$MIZFILES/mml/$a.miz" "$d/"
  if (cd "$d" && timeout 600 "$BIN/makeenv" "$a" > makeenv.out 2>&1); then
    cp "$d/$a.miz" "$d/$a.dct" "$d/$a.prf" "$INPUTS/"
  else
    echo "$a" > "$INPUTS/failed/$a"
  fi
  rm -rf "$d"
}

scan_one() {
  a=$1
  d=$OUT/tmp
  rm -rf "$d"
  mkdir -p "$d"
  cp "$INPUTS/$a.miz" "$INPUTS/$a.dct" "$INPUTS/$a.prf" "$d/"
  rc=0
  (cd "$d" && timeout 600 "$SCANDRV" "$a") > "$d/out" 2>&1 || rc=$?
  {
    cat "$d/out"
    echo "RC $rc"
    echo "IDX"
    [ -f "$d/$a.idx" ] && sed "s|$MIZFILES|MIZFILES/|" "$d/$a.idx"
  } | sha256sum | cut -d' ' -f1 > "$OUT/$a.sha256"
  printf '%s\t%s\t%s\t%s\n' "$a" "$rc" "$(grep -c '^T ' "$d/out" || true)" \
    "$(grep -c '^E ' "$d/out" || true)" >> "$OUT/counts.tsv"
}

case "${1:-}" in
  --prepare-one) prepare_one "$2"; exit 0 ;;
  prepare)
    INPUTS=$(mkdir -p "$2" && cd "$2" && pwd)
    export INPUTS MIZFILES BIN=${BIN:-$ROOT/bin}
    mkdir -p "$INPUTS/failed"
    LIST=${ARTICLES:-$MIZFILES/mml.lar}
    "$ROOT/tests/mml/run_each.sh" scanprep "$LIST" "$SELF" --prepare-one
    rmdir "$INPUTS/tmp" 2>/dev/null || true
    echo "prepared $(ls "$INPUTS" | grep -c '\.miz$'), failed $(ls "$INPUTS/failed" | wc -l)"
    ;;
  scan)
    INPUTS=$(cd "$2" && pwd)
    OUT=$(mkdir -p "$3" && cd "$3" && pwd)
    rm -f "$OUT"/*.sha256 "$OUT/counts.tsv"
    for f in "$INPUTS"/*.miz; do
      scan_one "$(basename "$f" .miz)"
    done
    rm -rf "$OUT/tmp"
    sort -o "$OUT/counts.tsv" "$OUT/counts.tsv"
    awk -F'\t' '{ n++; t += $3; e += $4; if ($2 != 0) bad++ }
      END { printf "scanned %d articles, %d tokens, %d errors, %d nonzero exits\n", n, t, e, bad }' \
      "$OUT/counts.tsv"
    ;;
  *)
    echo "usage: run_mml.sh prepare INPUTS | scan INPUTS OUT" >&2
    exit 2
    ;;
esac

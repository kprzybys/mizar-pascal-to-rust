#!/bin/bash
# Parser golden master over the MML, in two phases:
#   run_mml.sh prepare INPUTS     runs makeenv on every article and keeps what
#                                 the parser reads: INPUTS/<a>.miz, .dct, .prf,
#                                 .frm
#   run_mml.sh mutate INPUTS N    adds N copies of random prepared articles
#                                 with tokens deleted or inserted after begin
#                                 (mutate.py), to exercise error recovery
#   run_mml.sh parse INPUTS OUT   parses every prepared article with PARSDRV
#                                 and writes OUT/<a>.sha256 (of .wsx, .frx,
#                                 .idx, .err and the exit code)
# Compare two parse outputs with diff -r.
# Environment:
#   MIZFILES  Mizar library (required)
#   BIN       directory with makeenv (prepare; default: <repo>/bin)
#   PARSDRV   the parser driver (parse; parsdrv built from parsdrv.dpr)
#   OUTEXTS   the output files hashed by parse (default: wsx frx idx err;
#             tests/msm uses this script with its driver and more files)
#   EXTS      the input files kept by prepare and given to the driver by
#             parse, those that exist (default: miz dct prf frm;
#             tests/analyzer keeps the whole environment the analyzer and
#             the exporter read)
#   SRC       directory with the articles' .miz files (prepare; default:
#             MIZFILES/mml)
#   ARTICLES  file with article names, instead of mml.lar (prepare)
#   RUNNER, PUEUE_WINDOW, JOBS   how prepare runs makeenv, see run_each.sh
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
EXTS=${EXTS:-miz dct prf frm}

prepare_one() {
  a=$1
  d=$INPUTS/tmp/$a
  rm -rf "$d"
  mkdir -p "$d"
  cp "${SRC:-$MIZFILES/mml}/$a.miz" "$d/"
  if (cd "$d" && timeout 600 "$BIN/makeenv" "$a" > makeenv.out 2>&1); then
    for e in $EXTS; do [ ! -f "$d/$a.$e" ] || cp "$d/$a.$e" "$INPUTS/"; done
  else
    echo "$a" > "$INPUTS/failed/$a"
  fi
  rm -rf "$d"
}

parse_one() {
  a=$1
  d=$OUT/tmp
  rm -rf "$d"
  mkdir -p "$d"
  for e in $EXTS; do [ ! -f "$INPUTS/$a.$e" ] || cp "$INPUTS/$a.$e" "$d/"; done
  rc=0
  (cd "$d" && timeout 600 "$PARSDRV" "$a") > /dev/null 2>&1 || rc=$?
  {
    for e in ${OUTEXTS:-wsx frx idx err}; do
      echo "== $e"
      [ -f "$d/$a.$e" ] && sed "s|$MIZFILES|MIZFILES/|" "$d/$a.$e"
    done
    echo "RC $rc"
  } | sha256sum | cut -d' ' -f1 > "$OUT/$a.sha256"
  printf '%s\t%s\t%s\n' "$a" "$rc" "$(cat "$d/$a.err" 2>/dev/null | wc -l)" >> "$OUT/counts.tsv"
}

case "${1:-}" in
  --prepare-one) prepare_one "$2"; exit 0 ;;
  prepare)
    INPUTS=$(mkdir -p "$2" && cd "$2" && pwd)
    export INPUTS MIZFILES EXTS SRC BIN=${BIN:-$ROOT/bin}
    mkdir -p "$INPUTS/failed"
    LIST=${ARTICLES:-$MIZFILES/mml.lar}
    "$ROOT/tests/mml/run_each.sh" parseprep "$LIST" "$SELF" --prepare-one
    rmdir "$INPUTS/tmp" 2>/dev/null || true
    echo "prepared $(ls "$INPUTS" | grep -c '\.miz$'), failed $(ls "$INPUTS/failed" | wc -l)"
    ;;
  mutate)
    python3 "$(dirname "$SELF")/mutate.py" "$2" "$3"
    ;;
  parse)
    INPUTS=$(cd "$2" && pwd)
    OUT=$(mkdir -p "$3" && cd "$3" && pwd)
    rm -f "$OUT"/*.sha256 "$OUT/counts.tsv"
    for f in "$INPUTS"/*.miz; do
      parse_one "$(basename "$f" .miz)"
    done
    rm -rf "$OUT/tmp"
    sort -o "$OUT/counts.tsv" "$OUT/counts.tsv"
    awk -F'\t' '{ n++; e += $3; if ($3 > 0) witherr++; if ($2 != 0) bad++ }
      END { printf "parsed %d articles, %d with errors (%d errors), %d nonzero exits\n", n, witherr, e, bad }' \
      "$OUT/counts.tsv"
    ;;
  *)
    echo "usage: run_mml.sh prepare INPUTS | mutate INPUTS N | parse INPUTS OUT" >&2
    exit 2
    ;;
esac

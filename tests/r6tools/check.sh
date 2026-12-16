#!/bin/bash
# Characterization test of the last seven Pascal programs (constr,
# replthls, lisppars, msplit, commextr, mglue, createvd) against the Pascal
# golden master (step R6.0 of docs/PORTING_HISTORY.md; interface:
# tests/r6tools/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the quick subset (gen_cases.py fast, a few
#       seconds) against tests/r6tools/expected/ (tracked). Needs
#       work/r6_inputs (tests/r6tools/prepare_inputs.sh) and MIZFILES;
#       skipped when the tools or the inputs are missing. BIN default:
#       <repo>/bin (skipped if it has no constr). --update rewrites
#       expected/ (only from the Pascal tools, BIN=work/oracle/newbuild17/bin).
#   check.sh golden              art + opts + edge + lib through 10 parallel
#       shards against GOLDEN (default work/r6_golden); BIN required; OUT
#       default work/r6_check.
# Comparison: tests/review/compare.py.
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
MODE=fast UPDATE=
for a in "$@"; do
  case $a in
    fast|golden) MODE=$a ;;
    --update) UPDATE=1 ;;
    *) echo "usage: check.sh [fast|golden] [--update]"; exit 2 ;;
  esac
done
export MIZFILES=${MIZFILES:-$ROOT/work/mizfiles}

if [ "$MODE" != fast ]; then
  : "${BIN:?BIN=<dir with the tools> is required for check.sh $MODE}"
  GOLDEN=${GOLDEN:-$ROOT/work/r6_golden}; OUT=${OUT:-$ROOT/work/r6_check}
  BIN=$BIN OUT=$OUT SET=$MODE REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$ROOT/tests/review/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "r6tools $MODE: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "r6tools $MODE: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/constr" ]; then echo "r6tools: SKIPPED (no $BIN/constr; set BIN)"; exit 0; fi
fi
for p in "$ROOT/work/r6_inputs/articles.txt" "$ROOT/work/r6_inputs/lib_cases.txt" "$MIZFILES/mml.ini"; do
  [ -f "$p" ] || { echo "r6tools: SKIPPED (no $p; see tests/r6tools/prepare_inputs.sh)"; exit 0; }
done
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
BIN=$BIN OUT=$TMPDIR/out SET=fast PAR=1 TIMEOUT=120 REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl" "$TMPDIR/out/times.tsv"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/constr" | grep -q library/core/src; then
    echo "r6tools: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "r6tools: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$ROOT/tests/review/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "r6tools: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "r6tools: FAILED"
  exit 1
fi

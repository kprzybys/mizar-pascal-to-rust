#!/bin/bash
# Characterization test of the parser-based tools (absedt, chklab, inacc,
# refrem, renthlab, dellink, unhereby) against the Pascal golden master (step
# R3.0 of docs/PORTING_HISTORY.md; interface: tests/parsertools/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the quick subset (gen_cases.py fast, 268
#       cases, a few seconds) against tests/parsertools/expected/ (tracked).
#       Needs work/pt_inputs (tests/parsertools/prepare_inputs.sh),
#       work/chk_inputs and MIZFILES (default
#       <repo>/work/mizfiles); skipped when missing. BIN
#       default: <repo>/bin (skipped if it has no absedt). --update rewrites
#       expected/ (only from the Pascal tools, BIN=work/oracle/newbuild17/bin).
#   check.sh golden              option matrix + mutants + edge + the 150
#       sample (2738 cases) through pueue against GOLDEN (default
#       work/pt_golden); BIN required; OUT default work/pt_check.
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
  GOLDEN=${GOLDEN:-$ROOT/work/pt_golden}; OUT=${OUT:-$ROOT/work/pt_check}
  BIN=$BIN OUT=$OUT SET=$MODE REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$ROOT/tests/review/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "parsertools $MODE: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "parsertools $MODE: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/absedt" ]; then echo "parsertools: SKIPPED (no $BIN/absedt; set BIN)"; exit 0; fi
fi
for p in "$ROOT/work/pt_inputs/mutants.tsv" "$ROOT/work/chk_inputs/xboole_0.miz" "$MIZFILES/mml.ini"; do
  [ -f "$p" ] || { echo "parsertools: SKIPPED (no $p; see tests/parsertools/prepare_inputs.sh)"; exit 0; }
done
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
BIN=$BIN OUT=$TMPDIR/out SET=fast RUNNER=local TIMEOUT=60 REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl" "$TMPDIR/out/times.tsv"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/absedt" | grep -q library/core/src; then
    echo "parsertools: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "parsertools: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$ROOT/tests/review/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "parsertools: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "parsertools: FAILED"
  exit 1
fi

#!/bin/bash
# Characterization test of the review tools (relprem, chkrprem, relinfer,
# reliters, trivdemo) against the Pascal golden master (step R1.0 of
# docs/PORTING_HISTORY.md; interface: tests/review/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the quick subset (gen_cases.py fast, 285
#       cases, about 30 s) against tests/review/expected/ (tracked). Needs the
#       prepared inputs work/rev_inputs (tests/review/prepare_inputs.sh) and
#       work/chk_inputs and the library MIZFILES (default
#       <repo>/work/mizfiles); skipped when they are
#       missing. BIN default: <repo>/bin; if BIN is not given and bin/ has no
#       relprem, the test is skipped. --update rewrites expected/ (only from
#       the Pascal tools, BIN=work/oracle/newbuild17/bin).
#   check.sh golden              option matrix + mutants + edge + the 150
#       sample (2355 cases) through pueue against GOLDEN (default
#       work/rev_golden_opts); BIN required; OUT default work/rev_check_opts.
#   check.sh full                -q on the reduced list tests/review/rev_full_list.txt
#       against GOLDEN (default work/rev_golden_full); OUT default
#       work/rev_check_full.
# Comparison: tests/review/compare.py (byte for byte; FPC run-time error
# addresses and message-box padding masked; timeouts listed and excluded).
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
MODE=fast UPDATE=
for a in "$@"; do
  case $a in
    fast|golden|full) MODE=$a ;;
    --update) UPDATE=1 ;;
    *) echo "usage: check.sh [fast|golden|full] [--update]"; exit 2 ;;
  esac
done
export MIZFILES=${MIZFILES:-$ROOT/work/mizfiles}

if [ "$MODE" != fast ]; then
  : "${BIN:?BIN=<dir with the tools> is required for check.sh $MODE}"
  if [ "$MODE" = golden ]; then
    GOLDEN=${GOLDEN:-$ROOT/work/rev_golden_opts}; OUT=${OUT:-$ROOT/work/rev_check_opts}
  else
    GOLDEN=${GOLDEN:-$ROOT/work/rev_golden_full}; OUT=${OUT:-$ROOT/work/rev_check_full}
  fi
  BIN=$BIN OUT=$OUT SET=$MODE REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$DIR/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "review $MODE: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "review $MODE: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/relprem" ]; then echo "review: SKIPPED (no $BIN/relprem; set BIN)"; exit 0; fi
fi
for p in "$ROOT/work/rev_inputs/mutants.tsv" "$ROOT/work/chk_inputs/xboole_0.miz" "$MIZFILES/mml.ini"; do
  [ -f "$p" ] || { echo "review: SKIPPED (no $p; see tests/review/prepare_inputs.sh)"; exit 0; }
done
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
BIN=$BIN OUT=$TMPDIR/out SET=fast RUNNER=local TIMEOUT=60 REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl" "$TMPDIR/out/times.tsv"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/relprem" | grep -q library/core/src; then
    echo "review: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "review: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$DIR/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "review: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "review: FAILED"
  exit 1
fi

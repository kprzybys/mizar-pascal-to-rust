#!/bin/bash
# Characterization test of the environment and vocabulary tools (envget,
# irrvoc, irrths, tokenizer, findvoc, listvoc, checkvoc) against the Pascal golden master (step R4.0 of
# docs/PORTING_HISTORY.md; interface: tests/envtools/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the quick subset (gen_cases.py fast, a few
#       seconds) against tests/envtools/expected/ (tracked). Needs
#       work/env_inputs (tests/envtools/prepare_inputs.sh) and
#       MIZFILES (default <repo>/work/mizfiles); skipped
#       when missing. BIN default: <repo>/bin (skipped if it has no
#       envget). --update rewrites expected/ (only from the Pascal tools,
#       BIN=work/oracle/newbuild17/bin).
#   check.sh golden              mml + opts + edge + vocab + vopts
#       through pueue against GOLDEN (default work/envtools_golden); BIN
#       required; OUT default work/envtools_check.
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
  GOLDEN=${GOLDEN:-$ROOT/work/envtools_golden}; OUT=${OUT:-$ROOT/work/envtools_check}
  BIN=$BIN OUT=$OUT SET=$MODE REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$ROOT/tests/review/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "envtools $MODE: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "envtools $MODE: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/envget" ]; then echo "envtools: SKIPPED (no $BIN/envget; set BIN)"; exit 0; fi
fi
for p in "$ROOT/work/env_inputs/art/mu_all_partfun4.miz" "$ROOT/work/env_inputs/voc/tarski.voc" "$MIZFILES/mml.ini"; do
  [ -f "$p" ] || { echo "envtools: SKIPPED (no $p; see tests/envtools/prepare_inputs.sh)"; exit 0; }
done
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
BIN=$BIN OUT=$TMPDIR/out SET=fast RUNNER=local TIMEOUT=60 REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl" "$TMPDIR/out/times.tsv"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/envget" | grep -q library/core/src; then
    echo "envtools: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "envtools: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$ROOT/tests/review/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "envtools: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "envtools: FAILED"
  exit 1
fi

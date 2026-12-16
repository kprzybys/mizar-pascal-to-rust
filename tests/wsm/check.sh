#!/bin/bash
# Characterization test of the XML processors (wsmparser, msmprocessor,
# esmprocessor) against the Pascal golden master (step R5.0 of
# docs/PORTING_HISTORY.md; interface: tests/wsm/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the quick subset (gen_cases.py fast, a few
#       seconds) against tests/wsm/expected/ (tracked). Needs
#       work/parse_inputs (tests/parser/run_mml.sh prepare + mutate) and
#       MIZFILES (default <repo>/work/mizfiles); skipped
#       when missing. BIN default: <repo>/bin (skipped if it has no
#       wsmparser). --update rewrites expected/ (only from the Pascal tools,
#       BIN=work/oracle/newbuild17/bin).
#   check.sh golden              chain (every MML article) + mutants + opts +
#       edge through pueue against GOLDEN (default work/wsm_golden); BIN
#       required; OUT default work/wsm_check.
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
  GOLDEN=${GOLDEN:-$ROOT/work/wsm_golden}; OUT=${OUT:-$ROOT/work/wsm_check}
  BIN=$BIN OUT=$OUT SET=$MODE REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$ROOT/tests/review/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "wsm $MODE: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "wsm $MODE: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/wsmparser" ]; then echo "wsm: SKIPPED (no $BIN/wsmparser; set BIN)"; exit 0; fi
fi
for p in "$ROOT/work/parse_inputs/xboole_0.miz" "$ROOT/work/parse_inputs/mut_192_autgroup.miz" "$MIZFILES/mml.ini"; do
  [ -f "$p" ] || { echo "wsm: SKIPPED (no $p; see tests/parser/run_mml.sh)"; exit 0; }
done
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
BIN=$BIN OUT=$TMPDIR/out SET=fast RUNNER=local TIMEOUT=60 REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl" "$TMPDIR/out/times.tsv"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/wsmparser" | grep -q library/core/src; then
    echo "wsm: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "wsm: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$ROOT/tests/review/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "wsm: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "wsm: FAILED"
  exit 1
fi

#!/bin/bash
# Characterization test of the addtools (errflag, addfmsg, remflags, chkerr,
# edtfile, prune) against the Pascal golden master (step R2.0 of
# docs/PORTING_HISTORY.md; interface: tests/addtools/INTERFACE.md).
# Usage:
#   check.sh [fast] [--update]   the synthetic cases (gen_cases.py fast, ~450,
#       about a second) with their own MIZFILES (mml.ini from base/pcmizver.pas,
#       fixtures/mizar.msg) against tests/addtools/expected/ (tracked).
#       BIN default: <repo>/bin; if BIN is not given and bin/ has no errflag,
#       the test is skipped. --update rewrites expected/ (only from Pascal).
#   check.sh full                every case (gen_cases.py full: + the 1862
#       chk_golden_err inputs through the mizf chain, edtfile/prune on MML)
#       through pueue, against GOLDEN (default work/addtools_golden, made by
#       run_cases.sh with BIN=work/oracle/newbuild17/bin); BIN required;
#       OUT default work/addtools_check.
# Comparison: tests/addtools/compare.py (byte for byte; FPC run-time error
# addresses in the console are masked).
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
MODE=fast UPDATE=
for a in "$@"; do
  case $a in
    fast|full) MODE=$a ;;
    --update) UPDATE=1 ;;
    *) echo "usage: check.sh [fast|full] [--update]"; exit 2 ;;
  esac
done

if [ "$MODE" = full ]; then
  : "${BIN:?BIN=<dir with the tools> is required for check.sh full}"
  GOLDEN=${GOLDEN:-$ROOT/work/addtools_golden}
  OUT=${OUT:-$ROOT/work/addtools_check}
  BIN=$BIN OUT=$OUT SET=full REPO=$ROOT "$DIR/run_cases.sh" | tail -1
  python3 -I "$DIR/compare.py" "$GOLDEN" "$OUT" > "$OUT.cmp" || {
    tail -n 12 "$OUT.cmp"; echo "addtools full: DIFFERENCES (list: $OUT.cmp)"; exit 1; }
  tail -n 1 "$OUT.cmp"
  echo "addtools full: OK"
  exit 0
fi

if [ -z "${BIN:-}" ]; then
  BIN=$ROOT/bin
  if [ ! -x "$BIN/errflag" ]; then echo "addtools: SKIPPED (no $BIN/errflag; set BIN)"; exit 0; fi
fi
TMPDIR=$(mktemp -d)
trap 'chmod -R u+rwX "$TMPDIR" 2>/dev/null; rm -rf "$TMPDIR"' EXIT INT TERM
ver() { sed -n "s/.*PCMizar$1Nbr *= *\([0-9]*\);.*/\1/p" "$ROOT/base/pcmizver.pas"; }
mkdir "$TMPDIR/mizfiles"
printf '[Mizar verifier]\nMizarReleaseNbr=%s\nMizarVersionNbr=%s\nMizarVariantNbr=%s\n' \
  "$(ver Release)" "$(ver Version)" "$(ver Variant)" > "$TMPDIR/mizfiles/mml.ini"
cp "$DIR/fixtures/mizar.msg" "$TMPDIR/mizfiles/"
BIN=$BIN OUT=$TMPDIR/out SET=fast RUNNER=local KEEP_FILES=0 MIZFILES=$TMPDIR/mizfiles REPO=$ROOT \
  "$DIR/run_cases.sh" > "$TMPDIR/run.log" || { cat "$TMPDIR/run.log"; exit 1; }
rm -f "$TMPDIR/out/cases.jsonl"
if [ -n "$UPDATE" ]; then
  if strings "$BIN/errflag" | grep -q library/core/src; then
    echo "addtools: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  rm -rf "$DIR/expected"
  cp -r "$TMPDIR/out" "$DIR/expected"
  echo "addtools: expected/ updated ($(find "$DIR/expected" -type f | wc -l) files)"
  exit 0
fi
if python3 -I "$DIR/compare.py" "$DIR/expected" "$TMPDIR/out" > "$TMPDIR/cmp"; then
  echo "addtools: OK ($(wc -l < "$DIR/expected/summary.tsv") cases)"
else
  head -n 40 "$TMPDIR/cmp"
  echo "addtools: FAILED"
  exit 1
fi

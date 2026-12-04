#!/bin/sh
# Characterization test of base/numbers.pas: runs every call of cases.txt
# through numdrv and compares the results with expected.txt, line by line.
# expected.txt records the current behaviour, quirks included; regenerate it
# only for an intended change in behaviour:
#   python3 gen_cases.py > cases.txt && numdrv < cases.txt > expected.txt
set -eu

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

# The Rust library behind base/numbers.pas; same compiler mode as the
# Makefile (-Sdg).
(cd "$ROOT/rust" && cargo build --release --locked -j 8 --quiet)
if ! fpc -Sdg -Fu"$ROOT/base" -Fl"$ROOT/rust/target/release" -FE"$TMPDIR" -FU"$TMPDIR" "$DIR/numdrv.dpr" \
     > "$TMPDIR/build.log" 2>&1; then
  cat "$TMPDIR/build.log"
  echo "COMPILE FAILED: numdrv"
  exit 1
fi

"$TMPDIR/numdrv" < "$DIR/cases.txt" > "$TMPDIR/actual.txt"
if cmp -s "$DIR/expected.txt" "$TMPDIR/actual.txt"; then
  echo "numbers: $(wc -l < "$DIR/cases.txt") calls match"
  exit 0
fi
paste -d '\t' "$DIR/cases.txt" "$DIR/expected.txt" "$TMPDIR/actual.txt" |
  awk -F'\t' '$2 != $3 { n++; if (n <= 10) print "MISMATCH " $1 "\n  expected: " $2 "\n  actual:   " $3 }
              END { print n " of " NR " calls differ" }'
exit 1

#!/bin/sh
# Runs every tests/test_*.dpr; a failing, crashing or hanging test does not
# stop the others. Exit status is 1 if any test failed to compile or pass.
# TEST_TIMEOUT: seconds allowed per test (default 60).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT INT TERM
TEST_TIMEOUT=${TEST_TIMEOUT:-60}

sed -n 's/^[[:space:]]*PC\(Mizar[A-Za-z]*Nbr\)[[:space:]]*=[[:space:]]*\([0-9]*\);/\1=\2/p' \
  "$ROOT/base/pcmizver.pas" > "$TMPDIR/mml.ini"

failed=""
for src in "$ROOT"/tests/test_*.dpr; do
  name=$(basename "$src" .dpr)
  if ! fpc -Mdelphi -Fu"$ROOT/base" -Fu"$ROOT/kernel" -FE"$TMPDIR" -FU"$TMPDIR" \
       "$src" > "$TMPDIR/$name.build" 2>&1; then
    cat "$TMPDIR/$name.build"
    echo "COMPILE FAILED: $name"
    failed="$failed $name"
    continue
  fi
  rc=0
  MIZFILES="$TMPDIR" timeout "$TEST_TIMEOUT" "$TMPDIR/$name" || rc=$?
  if [ "$rc" -eq 124 ]; then
    echo "TIMEOUT after ${TEST_TIMEOUT}s: $name"
    failed="$failed $name"
  elif [ "$rc" -ne 0 ]; then
    echo "FAILED (exit $rc): $name"
    failed="$failed $name"
  fi
done

if [ -n "$failed" ]; then
  echo "FAILED TESTS:$failed"
  exit 1
fi
echo "ALL TESTS PASSED"

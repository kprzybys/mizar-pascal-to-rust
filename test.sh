#!/bin/sh
# Runs every tests/test_*.dpr and tests/*/check.sh; a failing, crashing or
# hanging test does not stop the others. Exit status is 1 if any test failed to compile or pass.
# TEST_TIMEOUT: seconds allowed per test (default 60).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT INT TERM
TEST_TIMEOUT=${TEST_TIMEOUT:-60}

sed -n 's/^[[:space:]]*PC\(Mizar[A-Za-z]*Nbr\)[[:space:]]*=[[:space:]]*\([0-9]*\);/\1=\2/p' \
  "$ROOT/base/pcmizver.pas" > "$TMPDIR/mml.ini"

# Rust libraries the Pascal units link (see base/numbers.pas).
(cd "$ROOT/rust" && cargo build --release --locked -j 8 --quiet)
RUSTLIB="$ROOT/rust/target/release"

failed=""
for src in "$ROOT"/tests/test_*.dpr; do
  name=$(basename "$src" .dpr)
  if ! fpc -Mdelphi -Fu"$ROOT/base" -Fu"$ROOT/kernel" -Fl"$RUSTLIB" -FE"$TMPDIR" -FU"$TMPDIR" \
       "$src" > "$TMPDIR/$name.build" 2>&1; then
    cat "$TMPDIR/$name.build"
    echo "COMPILE FAILED: $name"
    failed="$failed $name"
    continue
  fi
  rc=0
  MIZFILES="$TMPDIR" timeout "$TEST_TIMEOUT" "$TMPDIR/$name" > "$TMPDIR/$name.out" 2>&1 || rc=$?
  cat "$TMPDIR/$name.out"
  if [ "$rc" -eq 124 ]; then
    echo "TIMEOUT after ${TEST_TIMEOUT}s: $name"
    failed="$failed $name"
  elif [ "$rc" -ne 0 ]; then
    echo "FAILED (exit $rc): $name"
    failed="$failed $name"
  elif [ -f "$ROOT/tests/soundness_golden/$name.txt" ] &&
       ! cmp -s "$ROOT/tests/soundness_golden/$name.txt" "$TMPDIR/$name.out"; then
    # One line per case, stored from the Pascal run (tests/soundness_golden).
    diff "$ROOT/tests/soundness_golden/$name.txt" "$TMPDIR/$name.out" || true
    echo "OUTPUT DIFFERS FROM tests/soundness_golden/$name.txt: $name"
    failed="$failed $name"
  fi
done

# Characterization tests that bring their own data (tests/<name>/check.sh).
for check in "$ROOT"/tests/*/check.sh; do
  name=$(basename "$(dirname "$check")")
  rc=0
  timeout "$TEST_TIMEOUT" "$check" || rc=$?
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

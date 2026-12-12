#!/bin/sh
# Runs the soundness cargo tests (the .dpr sources are kept as reference;
# each test compares its output with tests/soundness_golden/<name>.txt) and
# every tests/*/check.sh; a failing, crashing or hanging test does not stop
# the others. Exit status is 1 if any test failed.
# TEST_TIMEOUT: seconds allowed per test (default 60).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
TEST_TIMEOUT=${TEST_TIMEOUT:-60}

# The Rust libraries and the soundness tests of the kernel.
(cd "$ROOT/rust" && cargo build --release --locked -j 8 --quiet)

failed=""
for t in mizar-numbers:test_numbers_soundness \
         mizar-kernel:test_schemes_soundness \
         mizar-kernel:test_equalizer_div_soundness; do
  pkg=${t%%:*}
  name=${t#*:}
  rc=0
  (cd "$ROOT/rust" && timeout "$TEST_TIMEOUT" cargo test --quiet -p "$pkg" --test "$name") || rc=$?
  if [ "$rc" -eq 124 ]; then
    echo "TIMEOUT after ${TEST_TIMEOUT}s: $name"
    failed="$failed $name"
  elif [ "$rc" -ne 0 ]; then
    echo "FAILED (exit $rc): $name"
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

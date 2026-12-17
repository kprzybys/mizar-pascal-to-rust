#!/bin/sh
# Runs the soundness cargo tests (the .dpr sources are kept as reference;
# each test compares its output with tests/soundness_golden/<name>.txt) and
# every tests/*/check.sh; a failing, crashing or hanging test does not stop
# the others. Exit status is 1 if any test failed.
# TEST_TIMEOUT: seconds allowed per test (default 60).
# TEST_SKIP: names of tests/<name>/check.sh not to run (tests/gate runs
#   minimml itself, with the candidate programs).
# TEST_MIZFILES: the library to use, for a work/ prepared with another
#   MIZFILES path than <repo>/work/mizfiles (the path is written into some
#   compared files).
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
TEST_TIMEOUT=${TEST_TIMEOUT:-60}
# The tests use the library in work/mizfiles. The path of the library is written
# into some compared files, so a MIZFILES of the user would give differences.
unset MIZFILES
if [ -n "${TEST_MIZFILES:-}" ]; then export MIZFILES="$TEST_MIZFILES"; fi

# The programs: the check.sh scripts run those in bin/, so bin/ must be built
# from the current sources.
make -C "$ROOT" >/dev/null

failed=""
skipped=""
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
  case " ${TEST_SKIP:-} " in *" $name "*) echo "$name: skipped (TEST_SKIP)"; continue ;; esac
  rc=0
  out=$(timeout "$TEST_TIMEOUT" "$check" 2>&1) || rc=$?
  printf '%s\n' "$out"
  case $out in *SKIPPED*) skipped="$skipped $name" ;; esac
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
if [ -n "$skipped" ]; then
  echo "NOT RUN (inputs missing, see tests/README.md):$skipped"
  echo "ALL OTHER TESTS PASSED"
else
  echo "ALL TESTS PASSED"
fi

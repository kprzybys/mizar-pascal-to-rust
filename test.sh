#!/bin/sh
# Runs the soundness cargo tests (the .dpr sources are kept as reference;
# each test compares its output with tests/soundness_golden/<name>.txt) and
# every tests/*/check.sh; a failing, crashing or hanging test does not stop
# the others. Exit status is 1 if any test failed, and also if a suite reported
# SKIPPED (an input or a tool is missing) that is not named in ALLOW_SKIP.
# ALLOW_SKIP: names of the suites that may skip (all or part of) their checks,
#   e.g. ALLOW_SKIP="envtools wsm" on a machine without the prepared work/.
# TEST_TIMEOUT: seconds allowed per test (default 60).
# TEST_SKIP: names of tests/<name>/check.sh not to run (tests/gate runs
#   minimml itself, with the candidate programs).
# TEST_ONLY: names of the tests to run (cargo test names or tests/<name>);
#   TEST_LIST=1 prints all names and exits (tests/gate runs each as a step).
# TEST_MIZFILES: the library to use, for a work/ prepared with another
#   MIZFILES path than <repo>/work/mizfiles (the path is written into some
#   compared files). If unset, GATE_L1_MIZFILES of tests/gate/local.env is used.
#   parsertools and review need it on a work/ prepared elsewhere.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
TEST_TIMEOUT=${TEST_TIMEOUT:-60}
# The tests use the library in work/mizfiles. The path of the library is written
# into some compared files, so a MIZFILES of the user would give differences.
unset MIZFILES
# Without TEST_MIZFILES, GATE_L1_MIZFILES of tests/gate/local.env (not committed) is used.
if [ -z "${TEST_MIZFILES:-}" ] && [ -f "$ROOT/tests/gate/local.env" ]; then
  TEST_MIZFILES=$(sed -n 's/^export GATE_L1_MIZFILES=\([^ #]*\).*/\1/p' "$ROOT/tests/gate/local.env" | sed "s|\$HOME|$HOME|" | head -n 1)
fi
if [ -n "${TEST_MIZFILES:-}" ]; then export MIZFILES="$TEST_MIZFILES"; fi

CARGO_TESTS="mizar-numbers:test_numbers_soundness
mizar-kernel:test_schemes_soundness
mizar-kernel:test_equalizer_div_soundness"
wanted() {
  case " ${TEST_SKIP:-} " in *" $1 "*) echo "$1: skipped (TEST_SKIP)"; return 1 ;; esac
  [ -z "${TEST_ONLY:-}" ] && return 0
  case " $TEST_ONLY " in *" $1 "*) return 0 ;; esac
  return 1
}
if [ "${TEST_LIST:-}" = 1 ]; then
  for t in $CARGO_TESTS; do echo "${t#*:}"; done
  for check in "$ROOT"/tests/*/check.sh; do basename "$(dirname "$check")"; done
  exit 0
fi

# The programs: the check.sh scripts run those in bin/, so bin/ must be built
# from the current sources.
make -C "$ROOT" >/dev/null

failed=""
skipped=""
for t in $CARGO_TESTS; do
  pkg=${t%%:*}
  name=${t#*:}
  wanted "$name" || continue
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
  wanted "$name" || continue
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
unallowed=""
for name in $skipped; do
  case " ${ALLOW_SKIP:-} " in *" $name "*) ;; *) unallowed="$unallowed $name" ;; esac
done
if [ -n "$unallowed" ]; then
  echo "SKIPPED TESTS NOT ALLOWED (inputs missing, see tests/README.md; to accept, set ALLOW_SKIP):$unallowed"
  exit 1
fi
if [ -n "$skipped" ]; then
  echo "NOT RUN, allowed by ALLOW_SKIP:$skipped"
  echo "ALL OTHER TESTS PASSED"
else
  echo "ALL TESTS PASSED"
fi

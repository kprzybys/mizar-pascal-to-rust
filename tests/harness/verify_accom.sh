#!/bin/bash
# Accommodator stage closing: Rust makeenv in bin: full MML on BUILD vs verifier_golden.
# REPO: the repository root (default: the one this script is in). The sums of
# some goldens contain the MIZFILES path, so compare runs made with the same one.
set -u
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$REPO/work"
B=${BUILD:-newbuild15}
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=${PUEUE_WINDOW:-8} BIN=$PWD/$B/bin
rm -rf v_$B
echo "verifier start $(date +%T)"
../tests/mml/run_verifier.sh v_$B > v_$B.log 2>&1; echo "verifier rc=$? $(date +%T)"
../tests/mml/compare_verifier.sh verifier_golden v_$B > v_$B.cmp 2>&1; echo "compare rc=$? $(tail -1 v_$B.cmp)"
echo FINISHED

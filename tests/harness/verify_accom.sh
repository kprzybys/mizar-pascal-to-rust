#!/bin/bash
# Accommodator stage closing: Rust makeenv in bin: full MML on BUILD vs verifier_golden.
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO/work"
B=${BUILD:-newbuild15}
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=${PUEUE_WINDOW:-8} BIN=$PWD/$B/bin
rm -rf v_$B
echo "verifier start $(date +%T)"
../tests/mml/run_verifier.sh v_$B > v_$B.log 2>&1; echo "verifier rc=$? $(date +%T)"
../tests/mml/compare_verifier.sh verifier_golden v_$B > v_$B.cmp 2>&1; echo "compare rc=$? $(tail -1 v_$B.cmp)"
echo FINISHED

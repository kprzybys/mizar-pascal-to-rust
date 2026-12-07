#!/bin/bash
# Pascal .err texts (normalized) for the articles with RC != 0 in work/acc_golden -> work/acc_golden_err/keep
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
export LC_ALL=C MIZFILES=$PWD/work/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/work/${BUILD:-newbuild14}/bin KEEP=err
for f in work/acc_golden/*.txt; do grep -q '^RC [^0]' $f && basename $f .txt; done > work/acc_golden_err.lst
ARTICLES=$PWD/work/acc_golden_err.lst tests/accom/run_mml.sh run work/acc_inputs work/acc_golden_err
for f in work/acc_golden_err/*.txt; do diff -q $f work/acc_golden/$(basename $f) >/dev/null || echo "NOT AS GOLDEN $f"; done
echo FINISHED

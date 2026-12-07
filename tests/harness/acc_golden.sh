#!/bin/bash
# Accommodator golden master (Pascal makeenv of BUILD) on work/acc_inputs, twice.
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO"
export LC_ALL=C MIZFILES=$PWD/work/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/work/${BUILD:-newbuild14}/bin
for o in ${OUTS:-acc_golden acc_golden2}; do
  echo "$o start $(date +%T)"; tests/accom/run_mml.sh run work/acc_inputs work/$o; echo "$o rc=$? $(date +%T)"
done
diff -r work/acc_golden work/acc_golden2 > work/acc_golden.diff && echo "IDENTICAL"
echo FINISHED

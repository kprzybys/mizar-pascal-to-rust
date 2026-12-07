#!/bin/bash
# Step 3 (numbers.pas -> Rust) verification: full MML, verifier and chktest,
# built from work/newbuild, compared with the golden masters.
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO/work"
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/${BUILD:-newbuild}/bin
rm -rf v_step3 c_step3
echo "verifier start $(date +%T)"
../tests/mml/run_verifier.sh v_step3 > v_step3.log 2>&1; echo "verifier rc=$? $(date +%T)"
../tests/mml/compare_verifier.sh verifier_golden v_step3 > v_step3.cmp 2>&1; echo "verifier compare rc=$? $(tail -1 v_step3.cmp)"
echo "chktest start $(date +%T)"
CHKTEST=$PWD/${BUILD:-newbuild}/chk/chktest REFRUN=$PWD/chk_golden ../tests/mml/run_chktest.sh c_step3 > c_step3.log 2>&1; echo "chktest rc=$? $(date +%T)"
python3 ../tests/mml/compare_chk.py chk_golden c_step3 > c_step3.cmp 2>&1; echo "chktest compare rc=$?"
head -8 c_step3.cmp
echo FINISHED

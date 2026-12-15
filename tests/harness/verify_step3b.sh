#!/bin/bash
# Step 3, reduced: wait for the full verifier run, compare it, then chktest on
# an arithmetic-heavy sample (tests/harness/chk_sample_step3.txt).
# REPO: the repository root (default: the one this script is in). The sums of
# some goldens contain the MIZFILES path, so compare runs made with the same one.
set -u
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$REPO/work"
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/${BUILD:-newbuild}/bin
while pgrep -f "run_verifier.sh v_step3" > /dev/null; do sleep 10; done
echo "verifier done $(date +%T): $(wc -l < v_step3/results.tsv) results"
../tests/mml/compare_verifier.sh verifier_golden v_step3 > v_step3.cmp 2>&1; echo "verifier compare rc=$? $(tail -1 v_step3.cmp)"
rm -rf c_step3
echo "chktest sample start $(date +%T)"
ARTICLES=$REPO/tests/harness/chk_sample_step3.txt CHKTEST=$PWD/${BUILD:-newbuild}/chk/chktest REFRUN=$PWD/chk_golden \
  ../tests/mml/run_chktest.sh c_step3 > c_step3.log 2>&1; echo "chktest rc=$? $(date +%T)"
# compare only the sampled articles
mkdir -p c_base/keep; rm -f c_base/keep/*
while read -r a; do cp chk_golden/keep/$a.chk chk_golden/keep/$a.err c_base/keep/ 2>/dev/null; grep -P "^$a\t" chk_golden/results.tsv; done < tests/harness/chk_sample_step3.txt | sort > c_base/results.tsv
python3 ../tests/mml/compare_chk.py c_base c_step3 > c_step3.cmp 2>&1; echo "chktest compare rc=$?"
head -8 c_step3.cmp
echo FINISHED

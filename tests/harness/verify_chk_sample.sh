#!/bin/bash
# Checker stage, pattern C: chktest built from HEAD (work/chkbuild_head) on a
# random sample (harness/chk_sample_checker.txt), compared with chk_golden.
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO/work"
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/${BUILD:-newbuild8}/bin
S=harness/chk_sample_checker.txt
rm -rf c_head c_head_base
echo "chktest sample start $(date +%T)"
ARTICLES=$PWD/$S CHKTEST=$PWD/chkbuild_head/chktest REFRUN=$PWD/chk_golden \
  ../tests/mml/run_chktest.sh c_head > c_head.log 2>&1; echo "chktest rc=$? $(date +%T)"
mkdir -p c_head_base/keep
while read -r a; do cp chk_golden/keep/$a.chk chk_golden/keep/$a.err c_head_base/keep/ 2>/dev/null; grep -P "^$a\t" chk_golden/results.tsv; done < $S | sort > c_head_base/results.tsv
python3 ../tests/mml/compare_chk.py c_head_base c_head > c_head.cmp 2>&1; echo "chktest compare rc=$?"
head -8 c_head.cmp
echo FINISHED

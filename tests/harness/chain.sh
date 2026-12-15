#!/bin/bash
# loop chain: mutants m4-m6, then golden master x2 + determinism compare
# REPO: the repository root (default: the one this script is in). The sums of
# some goldens contain the MIZFILES path, so compare runs made with the same one.
set -u
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
W=$REPO/work
export MIZFILES=$W/mizfiles
LOG=$W/chain.log
: > $LOG
for m in 4 5 6; do
  ARTICLES=${MUT_LIST:?file with article names} REFRUN=$W/mutval/base \
    CHKTEST=$W/mutval/bin_m$m/chktest tests/mml/run_chktest.sh $W/mutval/c_m$m 2>>$LOG
  echo "===== m$m" >> $LOG
  python3 tests/mml/compare_chk.py $W/mutval/base $W/mutval/c_m$m --details 3 \
    | grep -vE "^ERR FILES|^EXIT" >> $LOG
done
echo "MUTANTS DONE $(date)" >> $LOG
CHKTEST=$W/chkbuild/chktest tests/mml/run_chktest.sh $W/chk_golden 2>>$LOG
echo "GOLDEN1 DONE $(date)" >> $LOG
REFRUN=$W/chk_golden CHKTEST=$W/chkbuild/chktest tests/mml/run_chktest.sh $W/chk_golden2 2>>$LOG
echo "GOLDEN2 DONE $(date)" >> $LOG
python3 tests/mml/compare_chk.py $W/chk_golden $W/chk_golden2 --details 20 >> $LOG
echo "COMPARE exit=$? $(date)" >> $LOG
echo "CHAIN FINISHED" >> $LOG

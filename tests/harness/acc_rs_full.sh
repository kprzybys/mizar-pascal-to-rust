#!/bin/bash
# Rust makeenv (work/rsacc_bin) on work/acc_inputs -> work/$OUT with RERUN=1,
# compared line by line with the whole golden master work/acc_golden (every
# file, console, RC, rerun console, rerun RC).
# Usage: OUT=acc_rs8 acc_rs_full.sh
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
export LC_ALL=C MIZFILES=$PWD/work/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/work/rsacc_bin RERUN=1
echo "start $(date +%T)"
tests/accom/run_mml.sh run work/acc_inputs work/$OUT
eq=0; df=0; mi=0
: > work/$OUT.cmp
for g in work/acc_golden/*.txt; do
  a=$(basename "$g")
  if [ ! -f "work/$OUT/$a" ]; then mi=$((mi+1)); echo "missing $a" >> work/$OUT.cmp
  elif cmp -s "$g" "work/$OUT/$a"; then eq=$((eq+1))
  else df=$((df+1)); { echo "== $a"; diff "$g" "work/$OUT/$a"; } >> work/$OUT.cmp; fi
done
echo "equal $eq, different $df, missing $mi" | tee -a work/$OUT.cmp
echo FINISHED

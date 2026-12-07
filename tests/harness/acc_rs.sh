#!/bin/bash
# Rust makeenv (work/rsacc_bin) on work/acc_inputs -> work/$OUT, compared with the golden master.
# Usage: OUT=acc_rs2 EXTS="evl vcl dct dcx" acc_rs.sh
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
export LC_ALL=C MIZFILES=$PWD/work/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/work/rsacc_bin RERUN=0 KEEP=err
echo "start $(date +%T)"
tests/accom/run_mml.sh run work/acc_inputs work/$OUT
ERR_GOLDEN=work/acc_golden_err tests/accom/compare.sh work/acc_golden work/$OUT "$EXTS" > work/$OUT.cmp
echo "compare rc=$? $(date +%T)"; tail -1 work/$OUT.cmp
echo FINISHED

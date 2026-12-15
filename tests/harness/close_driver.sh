#!/bin/bash
# Driver stage closing: Rust verifier/exporter/transfer in bin (BUILD) —
# full MML verifier vs verifier_golden, full exporter vs exp_golden_full,
# transfer (miz2prel chain over the whole MML with Rust makeenv/exporter/transfer
# + edge cases) vs transfer_golden. Sequential parts, each through pueue.
# REPO: the repository root (default: the one this script is in). The sums of
# some goldens contain the MIZFILES path, so compare runs made with the same one.
set -u
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$REPO/work"
B=${BUILD:-newbuild17}; W=${PUEUE_WINDOW:-11}
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=$W
echo "verifier start $(date +%T)"
rm -rf v_$B
BIN=$PWD/$B/bin ../tests/mml/run_verifier.sh v_$B > v_$B.log 2>&1; echo "verifier rc=$? $(date +%T)"
../tests/mml/compare_verifier.sh verifier_golden v_$B > v_$B.cmp 2>&1; echo "compare: $(tail -1 v_$B.cmp)"
echo "exporter start $(date +%T)"
rm -rf e_$B
MIZBIN=$PWD/$B/bin ../tests/exporter/run_mml.sh ana_inputs e_$B > e_$B.log 2>&1; echo "exporter rc=$? $(date +%T)"
diff -r e_$B exp_golden_full > e_$B.diff 2>&1; echo "exporter diff rc=$? lines=$(wc -l < e_$B.diff)"
echo "transfer start $(date +%T)"
rm -rf t_$B
BIN=$PWD/$B/bin OUT=$PWD/t_$B bash $REPO/tests/harness/transfer_golden.sh > t_$B.log 2>&1; echo "transfer rc=$? $(date +%T)"
diff -r t_$B transfer_golden > t_$B.diff 2>&1; echo "transfer diff rc=$? lines=$(wc -l < t_$B.diff)"
echo FINISHED

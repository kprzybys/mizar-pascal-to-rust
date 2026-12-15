#!/bin/bash
# Console + RC + file golden master of the verifier (step 0a of
# docs/PORTING_HISTORY.md), through tests/verifier/run_opts.sh.
# Usage: BIN=<dir with verifier> OUT=<dir> vrf_opts.sh
#   Pascal: BIN=work/newbuild16/bin OUT=work/vrf_golden_opts
# then: diff -r work/vrf_golden_opts <OUT of the port>
# Part 1 (pueue, window 5, one task per article): the 116 articles of
# tests/verifier/opts_sample.txt (60 fast MML, 40 mutants with errors incl.
# the two RC 98 ones, 14 pragma articles, tarski_0 = axioms) from
# work/vrf_opts_inputs (hard links to work/chk_inputs + tarski_0 made by
# makeenv) under every configuration of CONFIGS.
# Part 2 (serial): start-up edge cases (run_opts.sh edge).
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
R=$PWD
BIN=$(cd "$BIN" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export LC_ALL=C MIZFILES=$R/work/mizfiles RUNNER=pueue PUEUE_WINDOW=${PUEUE_WINDOW:-5} BIN PROG=verifier
IN=$R/work/vrf_opts_inputs
LIST=${LIST:-$R/tests/verifier/opts_sample.txt}
export CONFIGS=${CONFIGS:-"none= q=-q p=-p a=-a c=-c l=-l s=-s u=-u x=-x ql=-ql q_l=-q,-l pq=-pq aq=-aq sq=-sq uq=-uq xq=-xq ac=-ac pa=-pa zq=-zq q_z=-q,-z a_c=-aq|-c a_cq=-aq|-cq p_c=-pq|-cq a_cs=-aq|-cs"}
if [ "${SKIP_RUN:-}" != 1 ]; then
  echo "== part 1 $(date +%T)"
  tests/verifier/run_opts.sh run "$IN" "$LIST" "$OUT"
fi
echo "== part 2 $(date +%T)"
EDGE_ERR=mut_070_real_1 EDGE_BIG=abcmiz_1 tests/verifier/run_opts.sh edge "$IN" "$OUT"
echo FINISHED

#!/bin/bash
# The bridges on work/${BUILD:-newbuild9} against the analyzer, exporter and
# pattern B golden masters.
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because the existing golden sums were made with MIZFILES spelled
# $REPO/work/mizfiles.
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO"
export LC_ALL=C MIZFILES=$PWD/work/mizfiles MIZBIN=$PWD/work/${BUILD:-newbuild9}/bin RUNNER=pueue PUEUE_WINDOW=8 TIMEOUT=3600
A="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl"
EXTS="$A" PARSDRV=$PWD/tests/analyzer/anadrv.sh OUTEXTS="xml err" \
  tests/parser/run_mml.sh parse work/ana_inputs work/r_${BUILD:-newbuild9}_ana 2>&1 | tail -1
diff -r -q work/ana_golden work/r_${BUILD:-newbuild9}_ana > work/r_${BUILD:-newbuild9}_ana.diff; echo "ana diff rc=$? $(wc -l < work/r_${BUILD:-newbuild9}_ana.diff)"
EXTS="$A" ANADRV_EXPORTER=1 PARSDRV=$PWD/tests/analyzer/anadrv.sh \
  OUTEXTS="xml err dfr dno dco dcl did drd dpr def the sch" \
  tests/parser/run_mml.sh parse work/ana_inputs work/r_${BUILD:-newbuild9}_exp 2>&1 | tail -1
diff -r -q work/ana_golden_expfull work/r_${BUILD:-newbuild9}_exp > work/r_${BUILD:-newbuild9}_exp.diff; echo "exp diff rc=$? $(wc -l < work/r_${BUILD:-newbuild9}_exp.diff)"
EXTS="$A eth esh" PARSDRV=$PWD/tests/checker/chkdrv.sh OUTEXTS="err" \
  tests/parser/run_mml.sh parse work/chk_inputs work/r_${BUILD:-newbuild9}_err 2>&1 | tail -1
diff -r -q work/chk_golden_err work/r_${BUILD:-newbuild9}_err > work/r_${BUILD:-newbuild9}_err.diff; echo "B diff rc=$? $(wc -l < work/r_${BUILD:-newbuild9}_err.diff)"
echo FINISHED

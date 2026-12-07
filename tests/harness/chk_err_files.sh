#!/bin/bash
# The verifier's .err files and exit codes on the 1862 inputs of
# work/chk_golden_err (work/chk_inputs: the MML articles and the parser
# mutants, with their whole environment), kept as files, not only as sums
# (step S0.4 of work/rest_plan.md, F3 moved forward).
#   1. the Pascal verifier of BUILD_PAS (default work/oracle/newbuild14/bin)
#      -> work/chk_err_<name>/ (sums, must equal work/chk_golden_err) and
#      the .err files -> work/chk_golden_err_files/ (+ counts.tsv: RC, lines)
#   2. the Rust verifier of BUILD_RS (default work/oracle/newbuild17/bin)
#      -> work/chk_err_<name>/ and its files -> work/chk_err_files_<name>/
#   3. sums and files compared: work/chk_err_files.cmp
# PART=pas|rs|cmp|all (default all). Through pueue, group PUEUE_GROUP
# (default oracle), window PUEUE_WINDOW (default 11).
# REPO: the repository root. Default: the /home/karol/mizar-refactor symlink,
# kept because work/chk_golden_err was made with MIZFILES spelled
# $REPO/work/mizfiles (the sums hash .err with that prefix replaced).
set -u
REPO=${REPO:-/home/karol/mizar-refactor}
cd "$REPO"
W=$REPO/work
PAS=${BUILD_PAS:-$W/oracle/newbuild14/bin}
RS=${BUILD_RS:-$W/oracle/newbuild17/bin}
export LC_ALL=C MIZFILES=$W/mizfiles RUNNER=pueue PUEUE_GROUP=${PUEUE_GROUP:-oracle} \
  PUEUE_WINDOW=${PUEUE_WINDOW:-11} TIMEOUT=3600
E="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl eth esh"
PART=${PART:-all}
run() { # BIN SUMS-DIR KEEP-DIR
  rm -rf "$2" "$3"
  echo "start $1 $(date +%T)"
  MIZBIN=$1 KEEPDIR=$3 EXTS="$E" PARSDRV=$REPO/tests/checker/chkdrv.sh OUTEXTS=err \
    tests/parser/run_mml.sh parse "$W/chk_inputs" "$2" 2>&1 | tail -2
  cp "$2/counts.tsv" "$3/counts.tsv"
  diff -r -q "$W/chk_golden_err" "$2" > "$2.diff"
  echo "done $(date +%T); sums vs chk_golden_err: $(wc -l < "$2.diff") differing"
}
[ "$PART" = all ] || [ "$PART" = pas ] && run "$PAS" "$W/chk_err_pas" "$W/chk_golden_err_files"
[ "$PART" = all ] || [ "$PART" = rs ] && run "$RS" "$W/chk_err_rs" "$W/chk_err_files_rs"
if [ "$PART" = all ] || [ "$PART" = cmp ]; then
  {
    echo "== sums (Pascal vs Rust)"; diff -r -q "$W/chk_err_pas" "$W/chk_err_rs"
    echo "== counts (article, RC, .err lines)"; diff "$W/chk_golden_err_files/counts.tsv" "$W/chk_err_files_rs/counts.tsv"
    echo "== files"; diff -r "$W/chk_golden_err_files" "$W/chk_err_files_rs"
  } > "$W/chk_err_files.cmp" 2>&1
  echo "compare: $(grep -c '^diff\|^Files\|^Only' "$W/chk_err_files.cmp") differing entries (work/chk_err_files.cmp)"
fi
echo FINISHED

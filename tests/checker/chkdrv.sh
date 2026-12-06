#!/bin/bash
# Characterization driver for the checker stage, for tests/parser/run_mml.sh
# as PARSDRV (in the article's directory, after makeenv):
#   CHKDRV=dump  chkdump (built from chkdump.dpr): the whole verifier, with
#                what the preparator hands to the checker recorded in
#                article.cdm (pattern A); .err is the verifier's
#   otherwise    the verifier (pattern B: .err and the exit code)
# MIZBIN: the directory with the verifier; CHKDUMP: the chkdump binary.
# The inputs and golden masters (from the repository root, MIZFILES set):
#   E="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl eth esh"
#   ARTICLES=<list> SRC=work/trans_inputs BIN=<dir with makeenv> EXTS="$E" \
#     tests/parser/run_mml.sh prepare work/chk_inputs
#   EXTS="$E" CHKDRV=dump CHKDUMP_NOCHECK=1 PARSDRV=tests/checker/chkdrv.sh OUTEXTS="cdm err" \
#     TIMEOUT=3600 tests/parser/run_mml.sh parse work/chk_inputs work/chk_golden_dump
#   (with CHKDUMP_TRACE=1 instead of CHKDUMP_NOCHECK=1, the checker too, with
#   its stages -> work/chk_golden_trace; the preparator alone; with
#   CHKDUMP_ENVONLY=1 as well, the environment
#   alone -> work/chk_golden_env)
#   EXTS="$E" PARSDRV=tests/checker/chkdrv.sh OUTEXTS="err" \
#     TIMEOUT=3600 tests/parser/run_mml.sh parse work/chk_inputs work/chk_golden_err
# (with RUNNER=pueue). The console output is not compared.
#   CHKDRV=dumpcheck  chkdump with the checker run, the verdicts cut out of
#                article.cdm: with CHKDUMP_NOCHECK=1's golden master, it
#                checks that the checker leaves nothing the preparator reads
#                (equal where the checker reports no errors)
if [ "${CHKDRV:-}" = dump ]; then
  exec "$CHKDUMP" -q "$1"
fi
if [ "${CHKDRV:-}" = dumpcheck ]; then
  rc=0
  CHKDUMP_NOCHECK= "$CHKDUMP" -q "$1" || rc=$?
  awk '/^ *<Verdict>$/ { v = 1 } !v { print } /^ *<\/Verdict>$/ { v = 0 }' \
    "$1.cdm" > "$1.cdm.tmp" && mv "$1.cdm.tmp" "$1.cdm"
  exit "$rc"
fi
exec "$MIZBIN/verifier" -q "$1"

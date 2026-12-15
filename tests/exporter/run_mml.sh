#!/bin/bash
# Exporter golden master over the whole MML (step 0b of docs/PORTING_HISTORY.md):
# the exporter on every prepared article, with per article the SHA-256 of
# its output files and exit code (the format of work/ana_golden_expfull) and,
# separately, of its console.
# Usage: run_mml.sh INPUTS OUT
#   INPUTS  articles with their environment, as made by
#           tests/parser/run_mml.sh prepare (work/ana_inputs or work/chk_inputs)
#   OUT/<a>.sha256      .xml .err .dfr .dno .dco .dcl .did .drd .dpr .def
#                       .the .sch and the RC (tests/parser/run_mml.sh parse)
#   OUT/con/<a>.sha256  the console (expdrv.sh) and the RC
#   OUT/counts.tsv      article, RC, .err lines
# Environment: MIZFILES (required), MIZBIN (directory with the exporter,
# default <repo>/bin), EXPOPTS (default -q), RUNNER/PUEUE_WINDOW (see
# tests/mml/run_each.sh), TIMEOUT.
# Compare with the golden: diff -r OUT work/exp_golden_full (or, for the
# files, OUT/<a>.sha256 against work/ana_golden_expfull).
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
: "${MIZFILES:?MIZFILES must be set}"
export MIZBIN=$(cd "${MIZBIN:-$ROOT/bin}" && pwd) EXPOPTS=${EXPOPTS--q}
EXTS="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl" \
  PARSDRV=$ROOT/tests/exporter/expdrv.sh \
  OUTEXTS="xml err dfr dno dco dcl did drd dpr def the sch" EXTRA_HASHES=con \
  exec "$ROOT/tests/parser/run_mml.sh" parse "$1" "$2"

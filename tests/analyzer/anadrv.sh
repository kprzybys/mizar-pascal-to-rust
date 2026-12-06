#!/bin/bash
# Characterization driver for the analyzer stage, for tests/parser/run_mml.sh
# as PARSDRV: runs the verifier up to the analyzer (verifier -a: parser,
# MSM, transfer, Analyze), which writes article.xml and .err; with
# ANADRV_EXPORTER=1, the exporter instead, which analyzes with
# Verifying=false and AxiomsAllowed and then writes what Save* in
# kernel/extunit.pas stores from the analyzer's state: .dfr, .dno, .dco,
# .dcl, .did, .drd, .dpr, .def (and .the, .sch from the checker stage).
#   anadrv.sh article   (in the article's directory, after makeenv)
# MIZBIN: the directory with verifier and exporter.
# The inputs and golden master (from the repository root, MIZFILES set):
#   ARTICLES=<list> SRC=work/trans_inputs BIN=<dir with makeenv> \
#   EXTS="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl" \
#     tests/parser/run_mml.sh prepare work/ana_inputs
#   EXTS=... PARSDRV=tests/analyzer/anadrv.sh OUTEXTS="xml err" \
#     tests/parser/run_mml.sh parse work/ana_inputs work/ana_golden
#   EXTS=... ANADRV_EXPORTER=1 PARSDRV=tests/analyzer/anadrv.sh \
#     OUTEXTS="xml err dfr dno dco dcl did drd dpr def the sch" \
#     tests/parser/run_mml.sh parse work/ana_inputs work/ana_golden_expfull
# (.the and .sch check the exporter's Pascal steps after the analyzer.)
# The console output is not compared.
if [ "${ANADRV_EXPORTER:-}" = 1 ]; then
  exec "$MIZBIN/exporter" -q "$1"
fi
exec "$MIZBIN/verifier" -a -q "$1"

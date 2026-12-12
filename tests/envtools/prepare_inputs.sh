#!/bin/bash
# Prepares the inputs of the envtools goldens (step R4.0 of work/rest_plan.md;
# tests/envtools/INTERFACE.md):
#   INPUTS/art  every MML article of work/chk_inputs (.miz .dct .prf .vcl,
#               hard links) with its .evl made by envget of ACCBIN, plus the
#               mutants mu_<kind>_<art> (irrelevant vocabularies, theorems,
#               schemes added after "environ"; environment by accom and
#               envget of ACCBIN; list INPUTS/art/mutants.txt)
#   INPUTS/voc  <name>.voc for every vocabulary of MIZFILES/mml.vct, the
#               edge vocabularies x_*, vocabulary lists *.VCT, name lists *.lst
#               (tests/envtools/make_inputs.py)
# Usage: [INPUTS=work/env_inputs] [ACCBIN=work/oracle/newbuild17/bin] prepare_inputs.sh
# About 1900 envget runs: run the script itself as one pueue task.
set -eu
export LC_ALL=C
ROOT=$(cd -P "$(dirname "$0")/../.." && pwd)
INPUTS=${INPUTS:-$ROOT/work/env_inputs}
ACCBIN=${ACCBIN:-$ROOT/work/oracle/newbuild17/bin}
CHK=${CHK_INPUTS:-$ROOT/work/chk_inputs}
export MIZFILES=${MIZFILES:-/home/karol/mizar-refactor/work/mizfiles}
rm -rf "$INPUTS"; mkdir -p "$INPUTS/art" "$INPUTS/voc"
python3 -I "$ROOT/tests/envtools/make_inputs.py" vocs "$MIZFILES/mml.vct" "$INPUTS/voc"
cd "$INPUTS/art"
for f in "$CHK"/*.miz; do
  a=$(basename "$f" .miz)
  for e in miz dct prf vcl; do ln "$CHK/$a.$e" "$a.$e"; done
  "$ACCBIN/envget" "$a" > /dev/null 2>&1 || echo "envget $a: rc $?"
  rm -f "$a.err"
done
: > mutants.txt
for a in partfun4 pardepap collsp t_0topsp topalg_7 modcat_1 xboole_1 unialg_3; do
  for k in all voc ths sch vth; do
    m=mu_${k}_$a
    d=$(mktemp -d -p "$INPUTS")
    python3 -I "$ROOT/tests/envtools/make_inputs.py" mutate "$CHK/$a.miz" "$d/$m.miz" "$k"
    if (cd "$d" && "$ACCBIN/accom" -q "$m" > /dev/null 2>&1 && "$ACCBIN/envget" "$m" > /dev/null 2>&1); then
      for e in miz dct prf vcl evl; do cp "$d/$m.$e" "$m.$e"; done
      echo "$m" >> mutants.txt
    else
      echo "mutant $m: accom/envget failed, left out"
    fi
    rm -rf "$d"
  done
done
echo "prepared $(find . -name '*.miz' | wc -l) articles ($(wc -l < mutants.txt) mutants), .evl: $(find . -name '*.evl' | wc -l); vocabularies: $(wc -l < ../voc/vocs.txt)"

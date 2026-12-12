#!/bin/bash
# Prepares the inputs of the R6.0 goldens (work/rest_plan.md;
# tests/r6tools/INTERFACE.md):
#   INPUTS/<art>.miz .dct .prf .evl   every MML article of /harness/env_inputs/art
#                                    (msplit: .miz; lisppars/replthls: .miz .dct .prf;
#                                     createvd: .evl; the chain: all)
#   INPUTS/articles.txt              their names
#   INPUTS/lib_cases.txt             "art has_the has_sch has_dcl": the
#                                    MIZFILES/prel/<l>/<art>.{the,sch,dcl} files
#                                    (constr reads its library from MIZFILES)
#   INPUTS/sgl_*.sgl                 constructor lists for constr -f:
#                                    sgl_ae_bciideal (a real one of
#                                    /harness/pt_inputs) and synthetic ones
# Usage: [INPUTS=work/r6_inputs] [ART_INPUTS=/harness/env_inputs/art]
#        [MIZFILES=/harness/mizfiles] [PT_INPUTS=/harness/pt_inputs] prepare_inputs.sh
set -eu
export LC_ALL=C
ROOT=$(cd -P "$(dirname "$0")/../.." && pwd)
INPUTS=${INPUTS:-$ROOT/work/r6_inputs}
ART_INPUTS=${ART_INPUTS:-/harness/env_inputs/art}
PT_INPUTS=${PT_INPUTS:-/harness/pt_inputs}
export MIZFILES=${MIZFILES:-/harness/mizfiles}
rm -rf "$INPUTS"; mkdir -p "$INPUTS"
cd "$INPUTS"
: > articles.txt
for f in "$ART_INPUTS"/*.miz; do
  a=$(basename "$f" .miz)
  cp "$ART_INPUTS/$a".{miz,dct,prf,evl} .
  echo "$a" >> articles.txt
done
# constructor lists for constr -f (MizInStream text: count, then one name per line)
cp "$PT_INPUTS/ae_bciideal.sgl" sgl_ae_bciideal.sgl
printf '0 \n' > sgl_empty.sgl
printf '2 \nHIDDEN\nTARSKI\n' > sgl_hidden_tarski.sgl
printf '3 \nHIDDEN\nTARSKI\nFUNCT_1\n' > sgl_three.sgl
printf '5 \nHIDDEN\n' > sgl_short.sgl
printf 'garbage\n' > sgl_garbage.sgl
printf '%s\n' '-3 ' 'HIDDEN' > sgl_neg.sgl
# library availability per article (for the constr cases)
: > lib_cases.txt
while read -r a; do
  l=${a:0:1}; th=0; sch=0; dcl=0
  [ -f "$MIZFILES/prel/$l/$a.the" ] && th=1
  [ -f "$MIZFILES/prel/$l/$a.sch" ] && sch=1
  [ -f "$MIZFILES/prel/$l/$a.dcl" ] && dcl=1
  echo "$a $th $sch $dcl" >> lib_cases.txt
done < articles.txt
echo "prepared $(wc -l < articles.txt) articles ($(du -sh . | cut -f1)), the/sch/dcl: $(awk '{t+=$2;s+=$3;d+=$4} END {print t, s, d}' lib_cases.txt)"

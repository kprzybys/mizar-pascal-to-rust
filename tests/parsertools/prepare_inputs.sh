#!/bin/bash
# Prepares the inputs of the parser-tool goldens (step R3.0 of work/rest_plan.md):
#   1. a copy of work/rev_inputs (tests/review/prepare_inputs.sh: truncated MML
#      articles tr_*, redundancy rv_*, parser-error pe_*, analyzer-error ae_*
#      mutants with their environment)
#   2. tests/parsertools/gen_mutants.py: the label mutants lb_* (list appended
#      to INPUTS/mutants.tsv)
#   3. the refrem inputs: the .err of relprem and of chkrprem of ACCBIN (default
#      the Pascal oracle work/oracle/newbuild17/bin) on every input, as
#      INPUTS/<name>.rpe and <name>.cpe (a case copies one to <name>.$er)
# MML articles are not prepared here: the cases take them from work/chk_inputs.
# Usage: [INPUTS=work/pt_inputs] [ACCBIN=...] prepare_inputs.sh
# Heavy part (3) is light enough (about 200 runs on small articles); run the
# script itself as one pueue task.
set -eu
export LC_ALL=C
ROOT=$(cd -P "$(dirname "$0")/../.." && pwd)
INPUTS=${INPUTS:-$ROOT/work/pt_inputs}
ACCBIN=${ACCBIN:-$ROOT/work/oracle/newbuild17/bin}
export MIZFILES=${MIZFILES:-/home/karol/mizar-refactor/work/mizfiles}
rm -rf "$INPUTS"; mkdir -p "$INPUTS"
cp "$ROOT"/work/rev_inputs/* "$INPUTS/"
rm -f "$INPUTS/verifier.tsv"
python3 -I "$ROOT/tests/parsertools/gen_mutants.py" "$ROOT/work/rev_inputs" "$INPUTS" >> "$INPUTS/mutants.tsv"
cd "$INPUTS"
cut -f1 mutants.tsv | while read -r n; do
  for t in relprem:rpe chkrprem:cpe; do
    d=$(mktemp -d -p "$INPUTS")
    cp "$n".* "$d/"
    (cd "$d" && { "$ACCBIN/${t%%:*}" -q "$n" > /dev/null 2>&1 || true; } && cp "$n.err" "$INPUTS/$n.${t##*:}")
    rm -rf "$d"
  done
done
echo "prepared $(wc -l < mutants.tsv) inputs in $INPUTS; non-empty .rpe: $(find . -name '*.rpe' -size +0 | wc -l), .cpe: $(find . -name '*.cpe' -size +0 | wc -l)"

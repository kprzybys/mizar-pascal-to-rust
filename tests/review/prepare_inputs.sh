#!/bin/bash
# Prepares the inputs of the review-tool goldens (step R1.0 of work/rest_plan.md):
#   1. tests/review/gen_mutants.py: truncated small MML articles and their
#      redundancy / parser-error / analyzer-error mutants -> INPUTS/<name>.miz
#      (list: INPUTS/mutants.tsv)
#   2. the environment of each with makeenv of ACCBIN (default the Pascal-era
#      oracle work/oracle/newbuild17/bin, whose makeenv is the Rust one of main
#      b44bd70), once: the environ step is not part of what the goldens compare
#   3. the verifier of ACCBIN on each (INPUTS/verifier.tsv: name, RC, .err lines,
#      error codes) to show which mutants are clean for the verifier
# MML articles are not prepared here: the cases take them from work/chk_inputs.
# Usage: [INPUTS=work/rev_inputs] [ACCBIN=...] prepare_inputs.sh
set -eu
export LC_ALL=C
ROOT=$(cd -P "$(dirname "$0")/../.." && pwd)
INPUTS=${INPUTS:-$ROOT/work/rev_inputs}
ACCBIN=${ACCBIN:-$ROOT/work/oracle/newbuild17/bin}
export MIZFILES=${MIZFILES:-/home/karol/mizar-refactor/work/mizfiles}
rm -rf "$INPUTS"; mkdir -p "$INPUTS"
python3 -I "$ROOT/tests/review/gen_mutants.py" "$ROOT/work/chk_inputs" "$INPUTS" > "$INPUTS/mutants.tsv.tmp"
mv "$INPUTS/mutants.tsv.tmp" "$INPUTS/mutants.tsv"
cd "$INPUTS"
: > verifier.tsv
cut -f1 mutants.tsv | while read -r n; do
  "$ACCBIN/makeenv" "$n" > "$n.acc.log" 2>&1 || { echo "makeenv $n failed"; cat "$n.acc.log"; exit 1; }
  rm -f "$n.acc.log" "$n.err"
  d=$(mktemp -d -p "$INPUTS")
  cp "$n".* "$d/"
  (cd "$d" && rc=0 && { "$ACCBIN/verifier" -q "$n" > /dev/null 2>&1 || rc=$?; } && echo "$n	$rc	$(cat "$n.err" 2>/dev/null | wc -l)	$(cut -d' ' -f3 "$n.err" 2>/dev/null | sort -n | uniq | tr '\n' ',')") >> verifier.tsv
  rm -rf "$d"
done
echo "prepared $(wc -l < mutants.tsv) inputs in $INPUTS; verifier RC!=0: $(awk -F'\t' '$2!=0' verifier.tsv | wc -l)"

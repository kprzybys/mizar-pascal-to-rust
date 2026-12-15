#!/bin/bash
# Prepares everything the tests need that is not in the repository, from an
# unpacked Mizar distribution: the library links and the test inputs, all
# under work/ (about 4 GB, not tracked).
#
# Usage: tests/prepare_all.sh MIZAR_SHARE [JOBS]
#   MIZAR_SHARE  the directory with mml/, prel/, mml.lar, mizar.dct ... of the
#                Mizar distribution (the goldens use MML 5.106)
#   JOBS         parallel processes (default: free cores)
# Needs the built programs in bin/ (run `make` first) and python3.
set -eu
export LC_ALL=C
ROOT=$(cd -P "$(dirname "$0")/.." && pwd)
[ $# -ge 1 ] || { sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
SHARE=$(cd -P "$1" && pwd)
[ $# -lt 2 ] || export JOBS=$2
W=$ROOT/work
[ -x "$ROOT/bin/makeenv" ] || { echo "prepare_all: no bin/makeenv; run make first"; exit 1; }
grep -q '^MMLVersion=5\.106' "$SHARE/mml.ini" ||
  echo "prepare_all: WARNING: this is not MML 5.106, the goldens will differ"

echo "== 1/6 library links: work/mizfiles"
"$ROOT/scripts/link_mml.sh" "$SHARE" "$W/mizfiles"
export MIZFILES=$W/mizfiles

echo "== 2/6 environment of every MML article: work/chk_inputs"
rm -rf "$W/chk_inputs" "$W/parse_inputs"
EXTS="miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl eth esh" \
  "$ROOT/tests/parser/run_mml.sh" prepare "$W/chk_inputs"

echo "== 3/6 parser inputs and 300 mutants: work/parse_inputs"
mkdir -p "$W/parse_inputs"
for e in miz dct prf frm; do
  find "$W/chk_inputs" -maxdepth 1 -name "*.$e" -exec ln -t "$W/parse_inputs" {} +
done
"$ROOT/tests/parser/run_mml.sh" mutate "$W/parse_inputs" 300

echo "== 4/6 review tools: work/rev_inputs"
"$ROOT/tests/review/prepare_inputs.sh"
echo "== 5/6 parser-based tools: work/pt_inputs"
"$ROOT/tests/parsertools/prepare_inputs.sh"
echo "== 6/6 environment, vocabulary and R6 tools: work/env_inputs, work/r6_inputs"
"$ROOT/tests/envtools/prepare_inputs.sh"
"$ROOT/tests/r6tools/prepare_inputs.sh"
echo "prepare_all: done; now run ./test.sh"

#!/bin/bash
# Compares a run of the Rust makeenv in the making with the golden master
# (both made by run_mml.sh run), on the files of the finished sub-steps.
# Usage: compare.sh GOLDEN OUT "EXT..."
# For an article whose golden has <a>.evl, the lines of the files with the
# given extensions must be equal. Without <a>.evl makeenv stopped after the
# environ: then every file line and the RC must be equal (not the console).
# Prints the differing articles and a summary; exit 1 on a difference.
set -u
export LC_ALL=C
G=$1 O=$2 EXTS=$3
pat="\\.($(echo "$EXTS" | tr ' ' '|')) "
ok=0 bad=0 missing=0
for f in "$G"/*.txt; do
  a=$(basename "$f" .txt)
  if [ ! -f "$O/$a.txt" ]; then missing=$((missing + 1)); echo "MISSING $a"; continue; fi
  if /usr/bin/grep -q "^$a\\.evl " "$f"; then
    g=$(/usr/bin/grep -E "$pat" "$f"); r=$(/usr/bin/grep -E "$pat" "$O/$a.txt")
  else
    g=$(/usr/bin/grep -v -E '^(console|rerun) ' "$f"); r=$(/usr/bin/grep -v -E '^(console|rerun) ' "$O/$a.txt")
  fi
  if [ "$g" = "$r" ]; then ok=$((ok + 1)); else bad=$((bad + 1)); echo "DIFF $a"; fi
done
echo "equal $ok, different $bad, missing $missing"
[ $bad = 0 ] && [ $missing = 0 ]

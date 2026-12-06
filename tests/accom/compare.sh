#!/bin/bash
# Compares a run of the Rust makeenv in the making with the golden master
# (both made by run_mml.sh run), on the files of the finished sub-steps.
# Usage: compare.sh GOLDEN OUT "EXT..."
# For an article whose golden has <a>.evl, the lines of the files with the
# given extensions must be equal. Without <a>.evl makeenv stopped after the
# environ: then every file line and the RC must be equal (not the console).
# With ERR_GOLDEN (a run of the Pascal makeenv with KEEP=err, on the articles
# with RC != 0) and OUT run with KEEP=err, the .err of an article with
# <a>.evl must also be a prefix of the Pascal .err (the later phases add
# their errors); an article missing in ERR_GOLDEN must have an empty .err.
# Prints the differing articles and a summary; exit 1 on a difference.
set -u
export LC_ALL=C
G=$1 O=$2 EXTS=$3 EG=${ERR_GOLDEN:-}
E0=$(printf '' | sha256sum | cut -d' ' -f1)
errprefix() { # ARTICLE: is OUT's .err a prefix of the Pascal one?
  local r=$O/keep/$1.err g=$EG/keep/$1.err n
  [ -f "$r" ] || return 1
  n=$(stat -c %s "$r")
  if [ -f "$g" ]; then cmp -s -n "$n" "$r" "$g" && [ "$(stat -c %s "$g")" -ge "$n" ]
  else /usr/bin/grep -q "^$1\\.err $E0\$" "$G/$1.txt" && [ "$n" = 0 ]; fi
}
pat="\\.($(echo "$EXTS" | tr ' ' '|')) "
ok=0 bad=0 missing=0
for f in "$G"/*.txt; do
  a=$(basename "$f" .txt)
  if [ ! -f "$O/$a.txt" ]; then missing=$((missing + 1)); echo "MISSING $a"; continue; fi
  if /usr/bin/grep -q "^$a\\.evl " "$f"; then
    g=$(/usr/bin/grep -E "$pat" "$f"); r=$(/usr/bin/grep -E "$pat" "$O/$a.txt")
    if [ -n "$EG" ] && ! errprefix "$a"; then r="$r (err)"; fi
  else
    g=$(/usr/bin/grep -v -E '^(console|rerun) ' "$f"); r=$(/usr/bin/grep -v -E '^(console|rerun) ' "$O/$a.txt")
  fi
  if [ "$g" = "$r" ]; then ok=$((ok + 1)); else bad=$((bad + 1)); echo "DIFF $a"; fi
done
echo "equal $ok, different $bad, missing $missing"
[ $bad = 0 ] && [ $missing = 0 ]

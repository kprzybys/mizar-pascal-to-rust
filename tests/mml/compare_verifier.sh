#!/bin/bash
# Compares two run_verifier.sh outputs (BASE, NEW): the article sets, the
# exit codes and .err line counts, and every recorded file checksum.
# Usage: compare_verifier.sh BASE NEW
# Exit status: 0 if identical, 1 otherwise.
set -eu
export LC_ALL=C
BASE=$1
NEW=$2

problems=0
report() { echo "$1"; problems=$((problems + 1)); }

# article, makeenv rc, verifier rc, .err lines (the time is ignored)
while read -r line; do
  report "RESULT $line"
done < <(diff <(cut -f1-4 "$BASE/results.tsv" | sort) <(cut -f1-4 "$NEW/results.tsv" | sort) |
         grep '^[<>]' || true)

files=0
for f in "$BASE"/sums/*.sha256; do
  a=$(basename "$f" .sha256)
  if [ ! -f "$NEW/sums/$a.sha256" ]; then
    report "MISSING IN NEW $a"
    continue
  fi
  files=$((files + $(wc -l < "$f")))
  while read -r d; do
    report "DIFF $a $d"
  done < <(diff "$f" "$NEW/sums/$a.sha256" | grep '^[<>]' | awk '{ print $1, $3 }' | sort -u -k2 || true)
done
for f in "$NEW"/sums/*.sha256; do
  a=$(basename "$f" .sha256)
  [ -f "$BASE/sums/$a.sha256" ] || report "MISSING IN BASE $a"
done

echo "articles=$(wc -l < "$BASE/results.tsv") files=$files problems=$problems"
[ "$problems" -eq 0 ]

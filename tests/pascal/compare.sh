#!/bin/bash
# Compares pure Pascal Mizar with the Rust port on the given articles.
# Both systems run makeenv and verifier on the same article and the same MIZFILES;
# the script compares every output file, the exit codes and the console text
# (the console with the progress lines of Parser/MSM/Analyzer and the times removed).
# Usage: PAS=<pure Pascal bin> [RS=<repo>/bin] [MIZFILES=...] [OUT=dir] compare.sh art.miz|name ...
# A name is taken from $MIZFILES/mml/<name>.miz; a path to a .miz file is used as it is.
set -u
export LC_ALL=C
: "${PAS:?PAS=<directory with the pure Pascal binaries> is required}"
: "${MIZFILES:?MIZFILES is required}"
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
RS=${RS:-$ROOT/bin}; OUT=${OUT:-$(mktemp -d)}
[ $# -gt 0 ] || { echo "usage: PAS=... compare.sh article ..."; exit 2; }
con() { tr '\r\b' '\n\n' < "$1" | grep -v '^$' | grep -vE '^(Parser|MSM|Analyzer)' |
        sed -E 's/ +[0-9]+:[0-9]{2}$//; s/mizaring: [0-9:]+/mizaring: T/'; }
bad=0
printf "%-12s %-7s %-7s %-9s %-6s %-9s %-7s %8s %8s\n" article mk_rc vrf_rc err_lines err files console pas_s rs_s
for arg in "$@"; do
  case $arg in *.miz) src=$arg; a=$(basename "$arg" .miz) ;; *) src=$MIZFILES/mml/$arg.miz; a=$arg ;; esac
  for b in pas rs; do
    B=$PAS; [ $b = rs ] && B=$RS; d=$OUT/$a/$b; rm -rf "$d"; mkdir -p "$d"; cp "$src" "$d/$a.miz"
    ( cd "$d" && "$B/makeenv" "$a" > ../$b.makeenv.out 2>&1; echo $? > ../$b.makeenv.rc
      t0=$(date +%s.%N); "$B/verifier" "$a" > ../$b.verifier.out 2>&1; echo $? > ../$b.verifier.rc
      echo "$(date +%s.%N) - $t0" | bc > ../$b.time )
  done
  c=$OUT/$a; nd=0
  diff <(cd $c/pas && find . -type f | sort) <(cd $c/rs && find . -type f | sort) > /dev/null || nd=list
  [ $nd = list ] || for f in $(cd $c/pas && find . -type f); do cmp -s "$c/pas/$f" "$c/rs/$f" || nd=$((nd+1)); done
  cons=same; diff <(con $c/pas.makeenv.out) <(con $c/rs.makeenv.out) > /dev/null &&
    diff <(con $c/pas.verifier.out) <(con $c/rs.verifier.out) > /dev/null || cons=DIFF
  mk="$(cat $c/pas.makeenv.rc)/$(cat $c/rs.makeenv.rc)"; vr="$(cat $c/pas.verifier.rc)/$(cat $c/rs.verifier.rc)"
  el="$(cat $c/pas/$a.err 2>/dev/null | wc -l)/$(cat $c/rs/$a.err 2>/dev/null | wc -l)"
  e=same; cmp -s $c/pas/$a.err $c/rs/$a.err || e=DIFF
  [ "$nd" = 0 ] && [ $cons = same ] && [ ${mk%/*} = ${mk#*/} ] && [ ${vr%/*} = ${vr#*/} ] || bad=$((bad+1))
  printf "%-12s %-7s %-7s %-9s %-6s %-9s %-7s %8.2f %8.2f\n" "$a" "$mk" "$vr" "$el" $e "$nd diff" $cons \
    "$(cat $c/pas.time)" "$(cat $c/rs.time)"
done
echo "outputs: $OUT"
[ $bad = 0 ] && echo "compare: all equal" || { echo "compare: $bad article(s) differ"; exit 1; }

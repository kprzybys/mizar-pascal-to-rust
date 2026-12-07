#!/bin/bash
# Extra golden master for the accommodator programs and options that the
# makeenv golden (work/acc_golden) does not cover.
# Usage: BIN=<dir with makeenv accom naccom> OUT=<dir> acc_opts.sh
#   Pascal: BIN=work/newbuild14/bin OUT=work/acc_golden_opts
#   Rust:   BIN=work/rsacc_bin      OUT=work/acc_rs_opts1
# then: diff -r work/acc_golden_opts work/acc_rs_opts1
# Part 1 (pueue, through tests/accom/run_mml.sh): every input of
# work/acc_opts_inputs under each configuration PROG/OPTS below, one
# subdirectory per configuration (makeenv ones with the rerun).
# Part 2 (serial): edge cases of the start of the programs: no article,
# a bad name, a missing article, a second (environ) name, and a MIZFILES
# without mml.vct / mizar.dct / mml.ini or with an incompatible mml.ini.
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
R=$PWD
BIN=$(cd "$BIN" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export LC_ALL=C MIZFILES=$R/work/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN
IN=$R/work/acc_opts_inputs
CONFIGS="accom: accom:-v accom:-f accom:-P accom:-e accom:-h accom:-l accom:-q accom:-s accom:-ehq naccom: makeenv:-n makeenv:-a makeenv:-q makeenv:-s makeenv:-l"
for c in $CONFIGS; do
  PROG=${c%%:*} OPTS=${c#*:}
  name=$PROG${OPTS:-_}
  [ "$OPTS" = "" ] && name=${PROG}_
  echo "== $name $(date +%T)"
  PROG=$PROG OPTS=$OPTS tests/accom/run_mml.sh run "$IN" "$OUT/$name" > /dev/null
done

# Part 2
MF=$R/work/acc_opts_mf
if [ ! -d "$MF" ]; then
  for v in novct nodct noini badini; do
    mkdir -p "$MF/$v"
    for f in "$R"/work/mizfiles/*; do ln -s "$(readlink -f "$f")" "$MF/$v/$(basename "$f")"; done
  done
  rm "$MF/novct/mml.vct" "$MF/nodct/mizar.dct" "$MF/noini/mml.ini" "$MF/badini/mml.ini"
  sed 's/MizarVersionNbr=2/MizarVersionNbr=1/' "$R/work/mizfiles/mml.ini" > "$MF/badini/mml.ini"
fi
E=$OUT/edge; rm -rf "$E"; mkdir -p "$E"
norm() { sed -e "s|$2|MIZFILES/|g" -e "s|$3|ARTDIR|g" "$1" |
  if [ "${1##*.}" = fil ]; then sed 's/^[0-9][0-9]*$/T/'; else cat; fi; }
edge() { # NAME MIZFILES PROG ARGS...
  n=$1 mf=$2 prog=$3; shift 3
  d=$E/tmp; rm -rf "$d"; mkdir -p "$d"
  cp "$IN/hc_dict.miz" "$IN/xboole_0.miz" "$d/"; cp -r "$IN/hc_dict.d/." "$d/"
  rc=0; (cd "$d" && MIZFILES=$mf "$BIN/$prog" "$@") > "$E/out" 2>&1 || rc=$?
  { (cd "$d" && find . -type f ! -name '*.miz' -printf '%P\n' | sort) | while read -r f; do
      echo "$f $(norm "$d/$f" "$mf/" "$d" | sha256sum | cut -d' ' -f1)"; done
    echo "console:"; norm "$E/out" "$mf/" "$d" | od -c | sed 's/^[0-7]* *//'
    echo "RC $rc"; } > "$E/$n.txt"
  rm -rf "$d" "$E/out"
}
for p in makeenv accom naccom; do
  edge ${p}_noarg "$R/work/mizfiles" $p
  edge ${p}_noarg_opt "$R/work/mizfiles" $p -q
  edge ${p}_badname "$R/work/mizfiles" $p a-b
  edge ${p}_missing "$R/work/mizfiles" $p nosuch
  edge ${p}_ext "$R/work/mizfiles" $p xboole_0.miz
  edge ${p}_envname "$R/work/mizfiles" $p xboole_0 envx
  for v in novct nodct noini badini; do
    edge ${p}_$v "$MF/$v" $p xboole_0
    edge ${p}_${v}_dict "$MF/$v" $p hc_dict
  done
done
echo FINISHED

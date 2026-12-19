#!/bin/bash
# Test of the accommodator programs `accom` and `naccom` against the Pascal golden master.
# Usage: check.sh [--update GOLDEN OPTS_GOLDEN]
# It builds the small library of tests/minimml (makeenv, verifier, exporter and transfer on
# its 56 articles, as tests/minimml/check.sh does), then runs, each in an empty directory:
#   - `accom` on the 53 of the 56 articles that are in the MML;
#   - `accom` with each option (-v -f -P -e -h -l -q -s -ehq) and `naccom` on `tarski` and
#     `xboole_0`.
# For every run it compares the SHA-256 of every file the program leaves, of its console
# output and its exit code (the library path and the directory are replaced by fixed names,
# and in .fil the file times by T; the same as tests/accom/run_mml.sh) with expected/files.txt.
# expected/files.txt comes from the Pascal programs (work/acc_golden: makeenv on the whole MML,
# whose files are the same as those of `accom`; work/acc_golden_opts: the options). For the
# default run only the files are compared, since the console of makeenv differs.
# --update rewrites expected/files.txt from the two golden directories (recorded with the
# Pascal programs by tests/harness/acc_golden.sh and acc_opts.sh).
# Environment: BIN (default <repo>/bin), JOBS (default: all cores), KEEP=1 keeps the work directory.
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
MM=$ROOT/tests/minimml
EXP=$DIR/expected/files.txt
CONFIGS="accom: accom:-v accom:-f accom:-P accom:-e accom:-h accom:-l accom:-q accom:-s accom:-ehq naccom:"
OPTART="tarski xboole_0"

if [ "${1:-}" = --update ]; then
  G=${2:?GOLDEN (work/acc_golden)} O=${3:?OPTS_GOLDEN (work/acc_golden_opts)}
  {
    while read -r a; do
      [ -f "$G/$a.txt" ] || continue   # hidden, tarski_0, tarski_a: not in the MML, no golden
      sed -n '/^console /q;p' "$G/$a.txt" | sed "s/^/accom_ $a /"
    done < "$MM/articles.txt"
    for c in $CONFIGS; do
      n=${c%%:*}${c#*:}; [ "$c" != "${c%:}" ] && n=${c%%:*}_
      [ "$n" = accom_ ] && continue   # the default run of accom is taken from work/acc_golden
      for a in $OPTART; do sed "s/^/$n $a /" "$O/$n/$a.txt"; done
    done
  } | sort -k1,1 -k2,2 -s > "$EXP"
  echo "accom: expected/files.txt recorded ($(wc -l < "$EXP") lines)"; exit 0
fi

BIN=$(cd "${BIN:-$ROOT/bin}" && pwd)
for p in accom naccom makeenv verifier exporter transfer; do
  [ -x "$BIN/$p" ] || { echo "accom: SKIPPED (no $BIN/$p; run make)"; exit 0; }
done
JOBS=${JOBS:-$(nproc)}
T=$(mktemp -d)
if [ -n "${KEEP:-}" ]; then echo "accom: work directory $T"; else trap 'rm -rf "$T"' EXIT INT TERM; fi
export MIZFILES=$T/mizfiles BIN T
unset OPTS

# the library, as in tests/minimml/check.sh
mkdir -p "$MIZFILES" "$T/out"
cp "$MM"/lib/* "$MIZFILES/"
cp -r "$MM/prel" "$MIZFILES/prel"
chmod -R u+w "$MIZFILES"
while read -r a; do
  mkdir -p "$T/w/$a/v" "$T/w/$a/e"
  cd "$T/w/$a/v"; cp "$MM/mml/$a.miz" .; "$BIN/makeenv" "$a" > /dev/null 2>&1 || true; "$BIN/verifier" -q "$a" > /dev/null 2>&1 || true
  cd "$T/w/$a/e"; cp "$MM/mml/$a.miz" .
  "$BIN/makeenv" "$a" > /dev/null 2>&1 || true; "$BIN/exporter" -q "$a" > /dev/null 2>&1 || true; "$BIN/transfer" "$a" -p > /dev/null 2>&1 || true
  [ ! -d prel ] || cp -r prel "$MIZFILES/"
  cd "$T"; rm -rf "${T:?}/w/$a"
done < "$MM/articles.txt"

norm() { # FILE DIR
  sed -e "s|$MIZFILES|MIZFILES/|g" -e "s|$2|ARTDIR|g" "$1" |
    if [ "${1##*.}" = fil ]; then sed 's/^[0-9][0-9]*$/T/'; else cat; fi
}
run_one() { # NAME PROG OPTS ARTICLE: "NAME ARTICLE FILE SUM" lines; the console and RC only for options
  local n=$1 prog=$2 opts=$3 a=$4 d rc=0
  d=$T/run/$n/$a; mkdir -p "$d"; cp "$MM/mml/$a.miz" "$d/"
  # shellcheck disable=SC2086
  (cd "$d" && "$BIN/$prog" $opts "$a") > "$d.out" 2>&1 || rc=$?
  {
    (cd "$d" && find . -type f ! -name "$a.miz" -printf '%P\n' | sort) | while read -r f; do
      echo "$f $(norm "$d/$f" "$d" | sha256sum | cut -d' ' -f1)"
    done
    if [ "$n" != accom_ ]; then
      echo "console $(norm "$d.out" "$d" | sha256sum | cut -d' ' -f1)"
      echo "RC $rc"
    fi
  } | sed "s/^/$n $a /" > "$T/out/$n.$a.txt"
}
export -f norm run_one
export MM
# one job per line: NAME PROG ARTICLE OPTS (tab separated)
{
  # the articles that have a golden record (not hidden, tarski_0, tarski_a)
  awk '$1 == "accom_" {print $2}' "$EXP" | uniq | while read -r a; do printf 'accom_\taccom\t%s\t\n' "$a"; done
  for c in $CONFIGS; do
    prog=${c%%:*} opts=${c#*:}; n=$prog$opts; [ -z "$opts" ] && n=${prog}_
    [ "$n" = accom_ ] && continue
    for a in $OPTART; do printf '%s\t%s\t%s\t%s\n' "$n" "$prog" "$a" "$opts"; done
  done
} > "$T/jobs.txt"
xargs -P "$JOBS" -d '\n' -I{} bash -c 'IFS=$(printf "\t") read -r n p a o <<< "$1"; run_one "$n" "$p" "$o" "$a"' _ {} < "$T/jobs.txt"
cat "$T"/out/*.txt | sort -k1,1 -k2,2 -s > "$T/actual.txt"
if ! diff "$EXP" "$T/actual.txt" > "$T/diff.txt"; then
  echo "accom: differs from the Pascal golden master (< expected, > actual)"; head -n 20 "$T/diff.txt"
  echo "accom: FAILED"; exit 1
fi
echo "accom: OK ($(wc -l < "$EXP") file records, $(wc -l < "$T/jobs.txt") runs of accom and naccom)"

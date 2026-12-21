#!/bin/bash
# End-to-end test of the main programs on a small part of the Mizar library.
# It needs nothing outside the repository. See README.md in this directory.
#   1. chain    makeenv, verifier, exporter and transfer on 56 articles in
#               dependency order; every article uses the library files that the
#               earlier ones have just produced
#   2. mutants  makeenv and verifier on damaged articles (mutants.py)
#   3. chktest  the checker on changed inferences of some articles
#   4. errors   tests/pascal_errors: errors of Pascal corrected in Rust (not
#               compared with Pascal; see PASCAL_ERRORS.md)
# A program that fails or crashes shows up as a difference.
# Usage: check.sh [--update]
#   --update  records expected/ (only with the pure Pascal programs in BIN;
#             part 3 is not recorded, see README.md)
# Environment: BIN (default <repo>/bin), CHKTEST (default the one cargo built),
#   JOBS (default: all cores), KEEP=1 keeps the work directory.
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
BIN=$(cd "${BIN:-$ROOT/bin}" && pwd)
CHKTEST=${CHKTEST:-${CARGO_TARGET_DIR:-$ROOT/rust/target}/release/chktest}
JOBS=${JOBS:-$(nproc)}
[ -x "$BIN/verifier" ] || { echo "minimml: SKIPPED (no $BIN/verifier; run make)"; exit 0; }
T=$(mktemp -d)
if [ -n "${KEEP:-}" ]; then echo "minimml: work directory $T"; else trap 'rm -rf "$T"' EXIT INT TERM; fi
export BIN T CHKTEST

# The sums of the files of the current directory. The library path, which some
# files contain, is replaced. The .fil is left out: it holds the times of the
# library files.
sums() {
  find . -type f ! -name '*.log' ! -name '*.fil' | sort | while read -r f; do
    printf '%s %s\n' "$(sed "s|$MIZFILES|MIZFILES|g" "$f" | sha256sum | cut -d' ' -f1)" "${f#./}"
  done
}
run() { # run PROGRAM ARGS: prints "PROGRAM rc"
  local p=$1 r=0; shift
  ${LIMIT:+timeout "$LIMIT"} "$BIN/$p" "$@" > "$p.log" 2>&1 || r=$?
  echo "rc $p $r"
}
mutant() {
  a=$1; mkdir -p "$T/m/$a"; cd "$T/m/$a"; cp "$T/mut/$a.miz" .
  { run makeenv "$a"; run verifier -q "$a"
    [ ! -f "$a.err" ] || cat "$a.err"; } > "$T/out/mutants/$a.txt"
  cd "$T"; rm -rf "$T/m/$a"
}
chk() {
  a=$1; mkdir -p "$T/c/$a"; cd "$T/c/$a"; cp "$DIR/mml/$a.miz" .
  { run makeenv "$a"; "$CHKTEST" -q "$a" > chktest.log 2>&1 || echo "chktest rc $?"
    if [ -f "$a.chk" ]; then sha256sum < "$a.chk"; wc -l < "$a.chk"; else echo "no .chk"; fi
  } > "$T/out/chktest/$a.txt"
}
export DIR; export -f run mutant chk sums

# A library that starts with only the files no program can make.
export MIZFILES=$T/mizfiles
mkdir -p "$MIZFILES" "$T/out/chain" "$T/out/mutants" "$T/out/chktest"
cp "$DIR"/lib/* "$MIZFILES/"
cp -r "$DIR/prel" "$MIZFILES/prel"
chmod -R u+w "$MIZFILES"

while read -r a; do
  mkdir -p "$T/w/$a/v" "$T/w/$a/e"
  cd "$T/w/$a/v"; cp "$DIR/mml/$a.miz" .
  { run makeenv "$a"; run verifier -q "$a"; sums; } > "$T/out/chain/$a.txt"
  cd "$T/w/$a/e"; cp "$DIR/mml/$a.miz" .
  { run makeenv "$a"; run exporter -q "$a"; run transfer "$a" -p; sums; } | sed 's/^/export /' >> "$T/out/chain/$a.txt"
  [ ! -d prel ] || cp -r prel "$MIZFILES/"
  cd "$T"; rm -rf "${T:?}/w/$a"
done < "$DIR/articles.txt"

n=$(python3 -I "$DIR/mutants.py" "$DIR/mml" "$DIR/mutate.txt" "$T/mut")
find "$T/mut" -name '*.miz' -printf '%f\n' | sed 's/\.miz$//' | sort |
  xargs -P "$JOBS" -I{} bash -c 'mutant {}'

if [ "${1:-}" = --update ]; then
  if strings "$BIN/verifier" | grep -q library/core/src; then
    echo "minimml: --update needs the pure Pascal programs in BIN"; exit 1
  fi
  for p in chain mutants; do rm -rf "$DIR/expected/$p"; mkdir -p "$DIR/expected"; done
  (cd "$T/out/chain" && grep -H . ./*.txt | sed 's|^\./||; s|\.txt:| |') > "$DIR/expected/chain.txt"
  (cd "$T/out/mutants" && grep -H . ./*.txt | sed 's|^\./||; s|\.txt:| |') > "$DIR/expected/mutants.txt"
  rmdir "$DIR/expected/chain" "$DIR/expected/mutants" 2>/dev/null || true
  echo "minimml: expected/ recorded ($(wc -l < "$DIR/articles.txt") articles, $n mutants)"
  exit 0
fi
parts="chain mutants"
if [ -x "$CHKTEST" ]; then
  xargs -P "$JOBS" -I{} bash -c 'chk {}' < "$DIR/chktest.txt"
  parts="$parts chktest"
  c="$(wc -l < "$DIR/chktest.txt") articles with chktest"
else
  c="chktest SKIPPED (no $CHKTEST)"
fi
bad=0
mkdir -p "$T/errors"; cd "$T/errors"; cp -r "$ROOT/tests/pascal_errors/dict" .
for f in "$ROOT"/tests/pascal_errors/*.miz; do
  a=$(basename "$f" .miz); cp "$f" .
  { run makeenv "$a"; run verifier -q "$a"; cat "$a.err"; } > "$a.txt"
  grep -H . "$a.txt" | sed 's|\.txt:| |'
done > "$T/errors.txt"
# damaged files of the environment (compared with Pascal when recorded); a
# damaged .xml is read by the checker alone (-c), after a complete run.
# The time limit is for a program that does not end.
for f in "$ROOT"/tests/pascal_errors/damaged/*; do
  a=$(basename "$f"); a=${a%.*}; cp "$DIR/mml/$a.miz" .
  c=
  [ "${f##*.}" != xml ] || { c=-c; "$BIN/makeenv" "$a" > /dev/null; "$BIN/verifier" -q "$a" > /dev/null || :; }
  { run makeenv "$a"; cp "$f" .; LIMIT=60 run verifier -q $c "$a"; cat "$a.err"; } > "$a.txt"
  grep -H . "$a.txt" | sed "s|\.txt:| ${f##*.} |"
done >> "$T/errors.txt"
diff "$ROOT/tests/pascal_errors/expected.txt" "$T/errors.txt" || {
  bad=1; echo "minimml: errors differs (< expected, > actual)"; }
cd "$T"
for p in $parts; do
  (cd "$T/out/$p" && grep -H . ./*.txt | sed 's|^\./||; s|\.txt:| |') > "$T/$p.txt"
  diff "$DIR/expected/$p.txt" "$T/$p.txt" > "$T/$p.diff" || {
    bad=1; echo "minimml: $p differs (< expected, > actual)"; head -n 20 "$T/$p.diff"; }
done
[ "$bad" = 0 ] || { echo "minimml: FAILED"; exit 1; }
echo "minimml: OK ($(wc -l < "$DIR/articles.txt") articles, $n mutants, $c)"

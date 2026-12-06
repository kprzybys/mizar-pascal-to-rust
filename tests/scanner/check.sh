#!/bin/bash
# Characterization test of base/scanner.pas and base/mscanner.pas: scans
# every cases/*.miz with fixture.dct through scandrv and compares the token
# stream, the errors, the exit code and the written .idx with expected/.
# expected/ records the current behaviour, quirks included; regenerate it
# only for an intended change in behaviour:
#   python3 gen_cases.py && ./check.sh --update
# Usage: check.sh [--update]
# SCANDRV=<driver> checks that driver instead of building scandrv.dpr (e.g.
# the Rust one, rust/target/release/scandrv).
set -eu
export LC_ALL=C

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

if [ -z "${SCANDRV:-}" ]; then
  (cd "$ROOT/rust" && cargo build --release --locked -j 8 --quiet)
  if ! fpc -Sdg -Fu"$ROOT/base" -Fl"$ROOT/rust/target/release" -FE"$TMPDIR" -FU"$TMPDIR" \
       "$DIR/scandrv.dpr" > "$TMPDIR/build.log" 2>&1; then
    cat "$TMPDIR/build.log"
    echo "COMPILE FAILED: scandrv"
    exit 1
  fi
  SCANDRV=$TMPDIR/scandrv
fi

# A minimal MIZFILES: the programs only check the version in mml.ini.
ver() { sed -n "s/.*PCMizar$1Nbr *= *\([0-9]*\);.*/\1/p" "$ROOT/base/pcmizver.pas"; }
mkdir "$TMPDIR/mizfiles"
printf '[Mizar verifier]\nMizarReleaseNbr=%s\nMizarVersionNbr=%s\nMizarVariantNbr=%s\n' \
  "$(ver Release)" "$(ver Version)" "$(ver Variant)" > "$TMPDIR/mizfiles/mml.ini"
export MIZFILES="$TMPDIR/mizfiles"

# Prints the observable result of scanning one case.
scan() {
  name=$1
  d=$TMPDIR/run/$name
  mkdir -p "$d"
  cp "$DIR/cases/$name.miz" "$d/"
  cp "$DIR/fixture.dct" "$d/$name.dct"
  echo '0 0 0' > "$d/$name.prf"
  opt=
  case $name in *_l) opt=-l ;; esac
  rc=0
  (cd "$d" && timeout 20 "$SCANDRV" $opt "$name") > "$d/out" 2>&1 || rc=$?
  cat "$d/out"
  echo "RC $rc"
  echo "IDX"
  if [ -f "$d/$name.idx" ]; then
    sed "s|$MIZFILES|MIZFILES|" "$d/$name.idx"
  fi
}

update=${1:-}
n=0
bad=0
for f in "$DIR"/cases/*.miz; do
  name=$(basename "$f" .miz)
  n=$((n + 1))
  scan "$name" > "$TMPDIR/$name.out"
  if [ "$update" = --update ]; then
    mkdir -p "$DIR/expected"
    cp "$TMPDIR/$name.out" "$DIR/expected/$name.out"
  elif ! cmp -s "$DIR/expected/$name.out" "$TMPDIR/$name.out"; then
    bad=$((bad + 1))
    echo "MISMATCH $name"
    diff "$DIR/expected/$name.out" "$TMPDIR/$name.out" | head -10 || true
  fi
done
if [ "$bad" -gt 0 ]; then
  echo "scanner: $bad of $n cases differ"
  exit 1
fi
echo "scanner: $n cases match"

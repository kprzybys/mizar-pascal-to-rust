#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Profile-guided build: builds the programs with counters, runs tests/minimml
# with them, and builds again with the profile, into bin/ (or $OUT).
# It needs llvm-profdata of an LLVM that can read the profiles of this rustc
# (`rustup component add llvm-tools`, or the package llvm of the distribution).
# Usage: tools/pgo.sh        (or: make pgo)
# Environment: OUT (default <repo>/bin), PROFDATA, JOBS,
#   TRAIN (a command that runs the programs in $BIN; default tests/minimml/check.sh)
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
OUT=${OUT:-$ROOT/bin}; JOBS=${JOBS:-8}
W=${CARGO_TARGET_DIR:-$ROOT/rust/target}/pgo
if [ -z "${PROFDATA:-}" ]; then
  PROFDATA=$(ls "$(cd "$ROOT/rust" && rustc --print sysroot)"/lib/rustlib/*/bin/llvm-profdata 2>/dev/null | head -n 1)
  for p in llvm-profdata llvm-profdata-{25,24,23,22,21}; do
    [ -n "$PROFDATA" ] || PROFDATA=$(command -v "$p" || true)
  done
fi
[ -n "$PROFDATA" ] || { echo "pgo: no llvm-profdata (rustup component add llvm-tools)"; exit 1; }
programs=$(make -s -C "$ROOT" print-programs)
build() { # target directory, flags of rustc
  (cd "$ROOT/rust" && RUSTFLAGS="${RUSTFLAGS:-} $2" CARGO_TARGET_DIR=$1 \
    cargo build --release --locked -q -j "$JOBS")
}
rm -rf "$W/raw"; mkdir -p "$W/raw" "$W/bin" "$OUT"
echo "pgo: build with counters"
build "$W/gen" "-Cprofile-generate=$W/raw"
for p in $programs; do cp "$W/gen/release/$p" "$W/bin/"; done
echo "pgo: training run"
BIN=$W/bin CHKTEST=$W/gen/release/chktest ${TRAIN:-$ROOT/tests/minimml/check.sh}
"$PROFDATA" merge -o "$W/merged.profdata" "$W/raw"
echo "pgo: build with the profile"
build "$W/use" "-Cprofile-use=$W/merged.profdata"
for p in $programs; do cp "$W/use/release/$p" "$OUT/"; done
echo "pgo: done, programs in $OUT"

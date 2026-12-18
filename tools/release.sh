#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the release archive of a tag: static programs (musl, no shared
# libraries) that run on any x86_64 Linux distribution, with the profile-guided
# build of tools/pgo.sh. The build runs in a Podman container (Alpine), from a
# clean export of the tag, so local changes do not get into it.
# Usage: tools/release.sh TAG [OUTDIR]     (default OUTDIR: <repo>/dist)
# Output: OUTDIR/mizar-rust-TAG-x86_64-linux.tar.gz and its .sha256
#
# aarch64 (by hand, the training run needs an aarch64 machine): in the image
# docker.io/messense/rust-musl-cross:aarch64-musl build the clean export with
# RUSTFLAGS=-Cprofile-generate=... and --target aarch64-unknown-linux-musl; run
# tests/minimml/check.sh with these programs on the aarch64 machine
# (LLVM_PROFILE_FILE=<dir>/%m-%p.profraw); merge the profiles with llvm-profdata
# (rustup component add llvm-tools) and build again with -Cprofile-use; check
# the result with tests/minimml/check.sh on the aarch64 machine.
set -eu
TAG=${1:?usage: tools/release.sh TAG [OUTDIR]}
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
OUT=$(mkdir -p "${2:-$ROOT/dist}" && cd "${2:-$ROOT/dist}" && pwd)
IMAGE=${IMAGE:-docker.io/library/rust:1.97-alpine}
NAME=mizar-rust-$TAG-x86_64-linux
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
git -C "$ROOT" archive --prefix=src/ "$TAG" | tar -x -C "$W"
cp "$ROOT/tools/release-INSTALL.md" "$W/INSTALL.md"
podman run --rm -v "$W:/w:Z" -e JOBS="${JOBS:-8}" -e NAME="$NAME" "$IMAGE" sh -euc '
  apk add -q bash make build-base python3 coreutils findutils grep sed diffutils tar
  rustup component add llvm-tools >/dev/null 2>&1
  cd /w/src
  OUT=/w/$NAME/bin tools/pgo.sh
  cp LICENSE README.md CHANGELOG.md scripts/link_mml.sh /w/$NAME/
  cp scripts/POSIX/* /w/$NAME/bin/
  cp "/w/INSTALL.md" /w/$NAME/INSTALL.md
  for f in /w/$NAME/bin/*; do
    file=$(od -An -c -N4 "$f" | tr -d " "); [ "$file" = "177ELF" ] || continue
    if readelf -d "$f" 2>/dev/null | grep -q NEEDED; then echo "dynamic: $f"; exit 1; fi
  done
  BIN=/w/$NAME/bin CHKTEST=/w/src/rust/target/pgo/use/release/chktest tests/minimml/check.sh
  cd /w && tar -czf $NAME.tar.gz --owner=0 --group=0 $NAME
'
cp "$W/$NAME.tar.gz" "$OUT/"
(cd "$OUT" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
echo "release: $OUT/$NAME.tar.gz"

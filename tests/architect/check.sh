#!/bin/bash
# Test of architect (MizarArchitect, not part of Mizar 8.2.1) on two small
# articles written for it: synx.miz, a library that is exported first, and
# syna.miz, which uses it (comments with the numbers of results, @blueprint
# uses, references inside and between the articles, a definition, a scheme,
# $CT, @proof, an error). Their library is minimml's lib/ and prel/.
# The graph, with and without the verifier, and the --dot and
# --mizar-macros files are compared with expected/. The JSON files are also
# validated against docs/architect/cpl-blueprint-graph-1.schema.json (when
# uvx is available).
# Usage: check.sh [--update]   (--update records expected/)
# Environment: BIN (default <repo>/bin), KEEP=1 keeps the work directory.
set -eu
export LC_ALL=C
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$DIR/../.." && pwd)
BIN=$(cd "${BIN:-$ROOT/bin}" && pwd)
[ -x "$BIN/architect" ] || { echo "architect: SKIPPED (no $BIN/architect; run make)"; exit 0; }
T=$(mktemp -d)
if [ -n "${KEEP:-}" ]; then echo "architect: work directory $T"; else trap 'rm -rf "$T"' EXIT INT TERM; fi

export MIZFILES=$T/mizfiles
mkdir -p "$MIZFILES" "$T/e/dict" "$T/out"
cp "$ROOT"/tests/minimml/lib/* "$MIZFILES/"
cp -r "$ROOT/tests/minimml/prel" "$MIZFILES/prel"
chmod -R u+w "$MIZFILES"
# synx into the library
cd "$T/e"; cp "$DIR/synx.miz" .; cp "$DIR/synx.voc" dict/
for p in "makeenv -q synx" "exporter -q synx" "transfer synx -p"; do
  $BIN/$p > /dev/null 2>&1 || { echo "architect: FAILED ($p)"; exit 1; }
done
cp -r prel "$MIZFILES/"

cd "$DIR"
A="$BIN/architect --repo-root $DIR --source-commit test"
$A synx.miz syna.miz --out "$T/out/graph.json" --dot "$T/out/graph.dot" \
  --mizar-macros "$T/out/macros.tex" --json-dir "$T/out/one" 2> "$T/out/stderr.txt"
$A --no-verify . --out "$T/out/noverify.json"
if [ "${1:-}" = --update ]; then
  rm -rf "$DIR/expected"; cp -r "$T/out" "$DIR/expected"
  echo "architect: expected/ recorded (draw the picture again: docs/architect/render.sh)"; exit 0
fi
diff -r "$DIR/expected" "$T/out" || { echo "architect: FAILED (< expected, > actual)"; exit 1; }
# the JSON files against the schema (needs uvx; skipped otherwise)
if command -v uvx > /dev/null 2>&1; then
  uvx check-jsonschema --schemafile "$ROOT/docs/architect/cpl-blueprint-graph-1.schema.json" \
    "$T/out/graph.json" "$T/out/noverify.json" "$T/out"/one/*.json \
    || { echo "architect: FAILED (schema)"; exit 1; }
else
  echo "architect: schema check SKIPPED (no uvx)"
fi
# the picture in the documentation is drawn from expected/graph.dot
SVG=$ROOT/docs/architect/example.svg
SUM=$(sha256sum "$DIR/expected/graph.dot" | cut -d' ' -f1)
if ! { [ -f "$SVG" ] && head -1 "$SVG" | grep -q "sha256 $SUM"; }; then
  echo "architect: FAILED (docs/architect/example.svg is not drawn from expected/graph.dot; run docs/architect/render.sh)"; exit 1
fi
echo "architect: OK"

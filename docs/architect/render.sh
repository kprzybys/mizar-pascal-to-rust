#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Draws docs/architect/example.svg from the graph of the test of architect
# (tests/architect/expected/graph.dot) with graphviz. The first line of the
# SVG records the sha256 of the .dot file; tests/architect/check.sh compares
# it, so a change of the graph without a new picture fails the test.
# Usage: docs/architect/render.sh   (needs `dot`)
set -eu -o pipefail
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
SRC=$DIR/../../tests/architect/expected/graph.dot
SUM=$(sha256sum "$SRC" | cut -d' ' -f1)
SVG=$(dot -Tsvg "$SRC" | sed '/^<?xml/d')
{ echo "<!-- source: tests/architect/expected/graph.dot sha256 $SUM -->"; echo "$SVG"; } > "$DIR/example.svg"
echo "docs/architect/example.svg"

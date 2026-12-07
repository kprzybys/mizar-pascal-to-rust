#!/bin/bash
# Exporter driver for tests/parser/run_mml.sh as PARSDRV (see run_mml.sh
# here): runs MIZBIN/exporter with EXPOPTS (default -q) on the article in
# the current directory and keeps its console, stdout and stderr together,
# in <article>.con with the article directory replaced by ARTDIR (MIZFILES
# is replaced by run_mml.sh); the exit code is the exporter's.
rc=0
"$MIZBIN/exporter" ${EXPOPTS--q} "$1" > "$1.cout" 2>&1 || rc=$?
sed "s|$PWD|ARTDIR|g" "$1.cout" > "$1.con"
rm -f "$1.cout"
exit $rc

#!/bin/bash
# Accommodator golden master: runs makeenv (or accom/naccom with options) on
# every article of an input directory and records, per article, the SHA-256
# of every file it leaves, the console output and the exit code.
# Usage: run_mml.sh prepare INPUTS      copies the MML articles (.miz) into
#                                       INPUTS (ARTICLES or mml.lar)
#        run_mml.sh mutate INPUTS N     adds N articles with a mutated
#                                       environ section (mutate_env.py)
#        run_mml.sh run INPUTS OUT      runs PROG on every INPUTS/<a>.miz
#                                       and writes OUT/<a>.txt
# Compare two runs with diff -r. An article may come with a directory
# INPUTS/<a>.d whose contents (dict/, prel/, ...) are copied next to it.
# Environment:
#   MIZFILES  Mizar library (required)
#   BIN       directory with the programs (run; default: <repo>/bin)
#   PROG      makeenv (default), accom or naccom
#   OPTS      options given to PROG (default: none)
#   RERUN     1 (default for makeenv): run makeenv a second time on the
#             result, which must find the environment up to date (CheckEvl)
#   ARTICLES  file with article names (prepare; run: instead of all .miz)
#   RUNNER, PUEUE_WINDOW, JOBS   how the tasks run, see tests/mml/run_each.sh
#   TIMEOUT   seconds allowed per program run (default 600)
#   KEEP      extensions (e.g. "err") of files also kept, normalized, as
#             OUT/keep/<file> (the first run's files, before the rerun)
# OUT/<a>.txt lists, sorted, "<file> <sha256>" of each file but the .miz,
# then "console <sha256>" and "RC <n>" (and the same for the rerun). Before
# hashing, the MIZFILES path and the article directory are replaced by fixed
# names, and in .fil the modification times (lines of digits) by T.
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)

norm() { # FILE: normalized contents to stdout
  sed -e "s|$MIZFILES|MIZFILES/|g" -e "s|$2|ARTDIR|g" "$1" |
    if [ "${1##*.}" = fil ]; then sed 's/^[0-9][0-9]*$/T/'; else cat; fi
}

run_one() {
  a=$1
  d=$OUT/tmp/$a
  rm -rf "$d"
  mkdir -p "$d"
  cp "$INPUTS/$a.miz" "$d/"
  [ ! -d "$INPUTS/$a.d" ] || cp -r "$INPUTS/$a.d/." "$d/"
  rc=0
  # shellcheck disable=SC2086
  (cd "$d" && timeout "${TIMEOUT:-600}" "$BIN/$PROG" $OPTS "$a") > "$OUT/tmp/$a.out" 2>&1 || rc=$?
  {
    (cd "$d" && find . -type f ! -name "$a.miz" -printf '%P\n' | sort) | while read -r f; do
      echo "$f $(norm "$d/$f" "$d" | sha256sum | cut -d' ' -f1)"
      case " $KEEP " in *" ${f##*.} "*) norm "$d/$f" "$d" > "$OUT/keep/$f" ;; esac
    done
    echo "console $(norm "$OUT/tmp/$a.out" "$d" | sha256sum | cut -d' ' -f1)"
    echo "RC $rc"
    if [ "$RERUN" = 1 ]; then
      rc=0
      (cd "$d" && timeout "${TIMEOUT:-600}" "$BIN/makeenv" "$a") > "$OUT/tmp/$a.out" 2>&1 || rc=$?
      echo "rerun console $(norm "$OUT/tmp/$a.out" "$d" | sha256sum | cut -d' ' -f1)"
      echo "rerun RC $rc"
    fi
  } > "$OUT/$a.txt"
  rm -rf "$d" "$OUT/tmp/$a.out"
}

case "${1:-}" in
  --run-one) run_one "$2"; exit 0 ;;
  prepare)
    INPUTS=$(mkdir -p "$2" && cd "$2" && pwd)
    while read -r a; do cp "$MIZFILES/mml/$a.miz" "$INPUTS/"; done < "${ARTICLES:-$MIZFILES/mml.lar}"
    echo "prepared $(ls "$INPUTS" | grep -c '\.miz$')"
    ;;
  mutate)
    python3 "$(dirname "$SELF")/mutate_env.py" "$2" "$3"
    ;;
  run)
    INPUTS=$(cd "$2" && pwd)
    OUT=$(mkdir -p "$3" && cd "$3" && pwd)
    PROG=${PROG:-makeenv}
    [ "$PROG" = makeenv ] && RERUN=${RERUN:-1} || RERUN=${RERUN:-0}
    rm -rf "$OUT"/*.txt "$OUT/tmp" "$OUT/keep"
    mkdir -p "$OUT/tmp" "$OUT/keep"
    export INPUTS OUT MIZFILES PROG RERUN TIMEOUT OPTS=${OPTS:-} KEEP=${KEEP:-} BIN=${BIN:-$ROOT/bin}
    if [ -n "${ARTICLES:-}" ]; then
      cp "$ARTICLES" "$OUT/tmp/articles.txt"
    else
      for f in "$INPUTS"/*.miz; do basename "$f" .miz; done > "$OUT/tmp/articles.txt"
    fi
    "$ROOT/tests/mml/run_each.sh" accom "$OUT/tmp/articles.txt" "$SELF" --run-one
    rm -rf "$OUT/tmp"
    grep -h '^RC' "$OUT"/*.txt | sort | uniq -c
    ;;
  *)
    echo "usage: run_mml.sh prepare INPUTS | mutate INPUTS N | run INPUTS OUT" >&2
    exit 2
    ;;
esac

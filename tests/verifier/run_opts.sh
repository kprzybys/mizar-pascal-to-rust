#!/bin/bash
# Console + exit code + file golden master of the verifier or the exporter
# (PROG) under many option sets, and of their start-up edge cases.
# Usage:
#   run_opts.sh run INPUTS LIST OUT   every article of LIST (one pueue task
#                                     per article, all configurations in it)
#                                     -> OUT/<config>/<a>.txt and <a>.con
#   run_opts.sh edge INPUTS OUT       the start-up edge cases, serially
#                                     -> OUT/edge/<case>.txt and <case>.con
# Compare two outputs with diff -r.
# INPUTS is a flat directory with the prepared environment of each article
# (<a>.miz and the files of EXTS, as made by tests/parser/run_mml.sh prepare,
# e.g. work/chk_inputs). The edge cases need xboole_0, tarski, tarski_0 and
# EDGE_ERR (an article with errors) and EDGE_BIG (one that runs a few
# seconds, for the signal cases) in INPUTS.
# Environment:
#   PROG      verifier (default) or exporter
#   BIN       directory with PROG (default: <repo>/bin)
#   MIZFILES  Mizar library (required)
#   CONFIGS   configurations, space separated, each NAME=OPTS or
#             NAME=PRE|OPTS: OPTS (words separated by commas) are given
#             before the article name; with PRE, PROG first runs with the
#             options PRE (its console and RC are recorded too) and then
#             with OPTS in the same directory. Example: "none= q=-q a_c=-aq|-c"
#   EXTS      input extensions copied (default: the checker's environment)
#   MF_VARIANTS  directory with MIZFILES variants novct nodct noini badini
#             (edge; made when missing; default <repo>/work/acc_opts_mf)
#   SIG_DELAY seconds before the signal cases interrupt EDGE_BIG (default 1)
#   RUNNER, PUEUE_WINDOW, JOBS   see tests/mml/run_each.sh; TIMEOUT per run
# Each <a>.txt lists the files the runs created or changed ("<file> <sha256>",
# sorted; "deleted <file>" for removed ones), then "RC <n>" (and "pre RC <n>").
# <a>.con is the console (stdout and stderr together, in order), <a>.pcon
# the PRE run's console. Normalisation, of files and consoles: the MIZFILES
# path -> "MIZFILES/", the article directory -> "ARTDIR", BIN -> "BINDIR"
# (the library when MIZFILES is unset or empty); consoles also
# have their times replaced: every match of the extended regex
#   [0-9]+(\.[0-9][0-9])?:[0-9][0-9]
# (mtime.ReportTime: "M:SS" with M right-aligned in 2 columns, or "H.MM:SS")
# becomes "T:TT" -- the pass times after "Parser  ", "MSM     ", "Analyzer",
# "Checker " and the "Time of mizaring:" line; the code addresses of an FPC
# backtrace ("$000000000043467A") become "$ADDR" (the number of frames
# stays). Everything else (the CR progress lines "\rChecker  [  47 *2]",
# bells, blank lines) is kept as is. In an edge case whose console names
# BINDIR (MIZFILES unset or empty: the library is the program's directory),
# the padding of the "**** ... ****" message boxes depends on the length of
# BIN, so there the spaces before a closing "****" are squeezed to one.
set -eu
export LC_ALL=C

SELF=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
EXTS=${EXTS:-miz dct prf frm atr cho dfs dfe dfx ecl eid eno epr erd ere sgl vcl eth esh}
PROG=${PROG:-verifier}

normfile() { # FILE DIR MIZFILES
  sed -e "s|$3|MIZFILES/|g" -e "s|$2|ARTDIR|g" -e "s|$BIN|BINDIR|g" "$1"
}
normcon() { # FILE DIR MIZFILES
  normfile "$@" | sed -E -e 's/[0-9]+(\.[0-9][0-9])?:[0-9][0-9]/T:TT/g' \
    -e 's/\$[0-9A-F]{16}/$ADDR/g'
}
snapshot() { # DIR: "<file> <sha256>" of every file, sorted
  (cd "$1" && find . -type f -printf '%P\n' | sort) | while read -r f; do
    echo "$f $(normfile "$1/$f" "$1" "$2" | sha256sum | cut -d' ' -f1)"; done
}
changes() { # BEFORE AFTER: created/changed lines, then deleted files
  comm -13 "$1" "$2"
  comm -23 <(cut -d' ' -f1 "$1") <(cut -d' ' -f1 "$2") | sed 's/^/deleted /'
}
copy_inputs() { # ARTICLE DIR
  for e in $EXTS; do [ ! -f "$INPUTS/$1.$e" ] || cp "$INPUTS/$1.$e" "$2/"; done
}

run_one() {
  a=$1
  for c in $CONFIGS; do
    name=${c%%=*} spec=${c#*=}
    pre= opts=$spec
    case "$spec" in *'|'*) pre=${spec%%|*} opts=${spec#*|} ;; esac
    o=$OUT/$name
    d=$OUT/tmp/$a
    rm -rf "$d"; mkdir -p "$d" "$o"
    copy_inputs "$a" "$d"
    snapshot "$d" "$MIZFILES" > "$d.before"
    prc=
    if [ -n "$pre" ]; then
      prc=0
      # shellcheck disable=SC2046
      (cd "$d" && timeout "${TIMEOUT:-600}" "$BIN/$PROG" $(echo "$pre" | tr , ' ') "$a") \
        > "$d.out" 2>&1 || prc=$?
      normcon "$d.out" "$d" "$MIZFILES" > "$o/$a.pcon"
    fi
    rc=0
    # shellcheck disable=SC2046
    (cd "$d" && timeout "${TIMEOUT:-600}" "$BIN/$PROG" $(echo "$opts" | tr , ' ') "$a") \
      > "$d.out" 2>&1 || rc=$?
    normcon "$d.out" "$d" "$MIZFILES" > "$o/$a.con"
    snapshot "$d" "$MIZFILES" > "$d.after"
    {
      changes "$d.before" "$d.after"
      [ -z "$prc" ] || echo "pre RC $prc"
      echo "RC $rc"
    } > "$o/$a.txt"
    rm -rf "$d" "$d.before" "$d.after" "$d.out"
  done
}

# ---------------------------------------------------------------- edge cases
E= MFV=
edge_setup() { # DIR: the articles of the edge cases
  copy_inputs xboole_0 "$1"; copy_inputs tarski "$1"; copy_inputs tarski_0 "$1"
  copy_inputs "$EDGE_ERR" "$1"
}
# edge NAME MIZFILES(or - for unset) [SETUP-COMMAND] -- ARGS...
# SETUP-COMMAND runs in the case's directory before the snapshot.
edge() {
  local n=$1 mf=$2 setup=$3; shift 4
  local d=$E/tmp; rm -rf "$d"; mkdir -p "$d"
  edge_setup "$d"
  [ -z "$setup" ] || (cd "$d" && eval "$setup")
  local nmf=${mf:-/nonexistent-empty-}; [ "$mf" = - ] && nmf=$MIZFILES
  snapshot "$d" "$nmf" > "$E/before"
  local rc=0
  if [ "$mf" = - ]; then
    (cd "$d" && env -u MIZFILES timeout 120 "$BIN/$PROG" "$@") > "$E/out" 2>&1 || rc=$?
  else
    (cd "$d" && MIZFILES=$mf timeout 120 "$BIN/$PROG" "$@") > "$E/out" 2>&1 || rc=$?
  fi
  chmod -R u+w "$d"
  snapshot "$d" "$nmf" > "$E/after"
  { changes "$E/before" "$E/after"; echo "RC $rc"; } > "$E/$n.txt"
  normcon "$E/out" "$d" "$nmf" > "$E/$n.con"
  if grep -q BINDIR "$E/$n.con"; then sed -E -i 's/ +\*\*\*\*$/ ****/' "$E/$n.con"; fi
  rm -rf "$d" "$E/before" "$E/after" "$E/out"
}
# signal NAME SIGNAL DELAY: PROG on EDGE_BIG interrupted after DELAY; the
# console up to the signal depends on timing, so only its last line (the
# message after the last CR or LF), the exit code and the error codes of the .err (not
# their positions) are recorded.
signal_case() {
  local n=$1 sig=$2 delay=$3
  local d=$E/tmp; rm -rf "$d"; mkdir -p "$d"
  copy_inputs "$EDGE_BIG" "$d"
  local rc=0
  (cd "$d" && timeout --preserve-status -s "$sig" "$delay" "$BIN/$PROG" "$EDGE_BIG") \
    > "$E/out" 2>&1 || rc=$?
  {
    echo "RC $rc"
    echo "last: $(normcon "$E/out" "$d" "$MIZFILES" | tr '\r' '\n' | grep -v '^$' | tail -n 1)"
    echo "err codes: $(awk '{ printf "%s ", $3 }' "$d/$EDGE_BIG.err" 2>/dev/null)"
  } > "$E/$n.txt"
  rm -rf "$d" "$E/out"
}

run_edge() {
  MFV=${MF_VARIANTS:-$ROOT/work/acc_opts_mf}
  if [ ! -d "$MFV" ]; then
    for v in novct nodct noini badini; do
      mkdir -p "$MFV/$v"
      for f in "$MIZFILES"/*; do ln -s "$(readlink -f "$f")" "$MFV/$v/$(basename "$f")"; done
    done
    rm "$MFV/novct/mml.vct" "$MFV/nodct/mizar.dct" "$MFV/noini/mml.ini" "$MFV/badini/mml.ini"
    sed 's/MizarVersionNbr=2/MizarVersionNbr=1/' "$MIZFILES/mml.ini" > "$MFV/badini/mml.ini"
  fi
  E=$OUT/edge; rm -rf "$E"; mkdir -p "$E"
  local M=$MIZFILES
  edge noarg "$M" '' --
  edge noarg_opt "$M" '' -- -q
  edge noarg_opts2 "$M" '' -- -q -a
  edge dash_only "$M" '' -- -
  edge empty_arg "$M" '' -- ''
  edge badname "$M" '' -- a-b
  edge badname_dot "$M" '' -- xboole.0.x
  edge missing "$M" '' -- nosuch
  edge missing_long "$M" '' -- averyveryverylongarticlename
  edge uppercase "$M" '' -- XBOOLE_0
  edge ext_miz "$M" '' -- xboole_0.miz
  edge ext_other_missing "$M" '' -- xboole_0.txt
  edge ext_other "$M" 'cp xboole_0.miz xboole_0.txt' -- xboole_0.txt
  edge ext_other_q "$M" 'cp xboole_0.miz xboole_0.txt' -- -q xboole_0.txt
  edge axm "$M" 'mv tarski_0.miz tarski_0.axm' -- tarski_0.axm
  edge axm_q "$M" 'mv tarski_0.miz tarski_0.axm' -- -q tarski_0.axm
  edge axioms_miz "$M" '' -- -q tarski_0
  edge axioms_miz_x "$M" '' -- -q -x tarski_0
  edge opt_after "$M" '' -- xboole_0 -q
  edge opt_between "$M" '' -- -q xboole_0 -a
  edge opt_unknown "$M" '' -- -z xboole_0
  edge opt_unknown_first "$M" '' -- -zq xboole_0
  edge opt_upper "$M" '' -- -Q xboole_0
  edge envname_missing "$M" '' -- xboole_0 envx
  edge envname_ok "$M" 'cp xboole_0.miz myart.miz' -- -q myart xboole_0
  edge envname_badname "$M" '' -- -q xboole_0 a-b
  edge three_names "$M" '' -- -q xboole_0 xboole_0 extra
  edge subdir "$M" 'mkdir sub; mv xboole_0.* sub/' -- -q sub/xboole_0
  edge subdir_ext "$M" 'mkdir sub; mv xboole_0.* sub/' -- -q sub/xboole_0.miz
  edge dotslash "$M" '' -- -q ./xboole_0
  edge abspath "$M" '' -- -q "$E/tmp/xboole_0"
  edge noprf "$M" 'rm xboole_0.prf' -- -q xboole_0
  edge nofrm "$M" 'rm xboole_0.frm' -- -q xboole_0
  edge nodct_env "$M" 'rm xboole_0.dct' -- -q xboole_0
  edge noatr "$M" 'rm xboole_0.atr' -- -q xboole_0
  edge noeno "$M" 'rm xboole_0.eno' -- -q xboole_0
  edge noeth "$M" 'rm xboole_0.eth' -- -q xboole_0
  edge emptymiz "$M" ': > xboole_0.miz' -- -q xboole_0
  edge stale_err "$M" 'echo "1 1 1" > xboole_0.err' -- -q xboole_0
  edge rodir "$M" 'chmod a-w .' -- -q xboole_0
  edge rodir_err "$M" 'touch xboole_0.err; chmod a-w . xboole_0.err' -- -q xboole_0
  edge err_article "$M" '' -- "$EDGE_ERR"
  edge err_article_s "$M" '' -- -s "$EDGE_ERR"
  edge err_article_sq "$M" '' -- -sq "$EDGE_ERR"
  edge c_noxml "$M" '' -- -c xboole_0
  for mf in - '' /nonexistent-mizfiles "$MFV/novct" "$MFV/nodct" "$MFV/noini" "$MFV/badini"; do
    case "$mf" in -) v=unset ;; '') v=empty ;; /nonexistent-mizfiles) v=nodir ;; *) v=${mf##*/} ;; esac
    edge mf_$v "$mf" '' -- -q xboole_0
    edge mf_${v}_noarg "$mf" '' --
  done
  signal_case sigint INT "${SIG_DELAY:-1}"
  signal_case sigterm TERM "${SIG_DELAY:-1}"
  signal_case sigquit QUIT "${SIG_DELAY:-1}"
}

case "${1:-}" in
  --run-one) run_one "$2"; exit 0 ;;
  run)
    : "${MIZFILES:?}" "${CONFIGS:?}"
    INPUTS=$(cd "$2" && pwd)
    OUT=$(mkdir -p "$4" && cd "$4" && pwd)
    rm -rf "$OUT/tmp"; mkdir -p "$OUT/tmp"
    grep -v '^ *$' "$3" > "$OUT/tmp/articles.txt"
    export INPUTS OUT MIZFILES PROG CONFIGS TIMEOUT EXTS BIN=${BIN:-$ROOT/bin}
    "$ROOT/tests/mml/run_each.sh" "$PROG-opts" "$OUT/tmp/articles.txt" "$SELF" --run-one
    rm -rf "$OUT/tmp"
    for c in $CONFIGS; do
      echo "${c%%=*}: $(cat "$OUT/${c%%=*}"/*.txt | grep '^RC' | sort | uniq -c | tr -s ' ' | tr '\n' ';')"
    done
    ;;
  edge)
    : "${MIZFILES:?}" "${EDGE_ERR:?}" "${EDGE_BIG:?}"
    INPUTS=$(cd "$2" && pwd)
    OUT=$(mkdir -p "$3" && cd "$3" && pwd)
    BIN=${BIN:-$ROOT/bin}
    run_edge
    grep -h '^RC' "$OUT"/edge/*.txt | sort | uniq -c
    ;;
  *)
    echo "usage: run_opts.sh run INPUTS LIST OUT | edge INPUTS OUT" >&2
    exit 2
    ;;
esac

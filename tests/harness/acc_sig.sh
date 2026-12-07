#!/bin/bash
# Signal handling of the accommodator programs (monitor.pas CatchSignal:
# SIGINT/SIGQUIT/SIGTERM -> RunTimeError(1255), "User break", exit 99).
# The program is blocked deterministically on a FIFO in place of an input
# file (mml.ini: before anything; mml.vct: after OpenErrors; a private .voc:
# Vocabularies phase; a local prel .dno: not blocking, error 802; the
# article: before InitExitProc), then signalled.
# Usage: BIN=<dir with makeenv accom naccom> OUT=<file> acc_sig.sh
#   Pascal: BIN=work/newbuild16/bin  Rust: BIN=work/rsacc_bin
# REPO: the repository root (default: two levels above this script).
set -u -m  # job control: background jobs keep SIGINT/SIGQUIT
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
R=$PWD
BIN=$(cd "$BIN" && pwd)
W=$(mktemp -d "${TMPDIR:-/tmp}/accsig.XXXXXX")
IN=$R/work/acc_inputs
mkmf() { # DIR FIFO-NAME
  mkdir -p "$1"
  for f in "$R"/work/mizfiles/*; do ln -s "$(readlink -f "$f")" "$1/$(basename "$f")"; done
  if [ -n "$2" ]; then rm "$1/$2"; mkfifo "$1/$2"; fi
}
mkmf "$W/mf_ini" mml.ini
mkmf "$W/mf_vct" mml.vct
mkmf "$W/mf" ""
: > "$OUT"
case1() { # NAME SIG MIZFILES SETUP PROG ARGS...
  n=$1 sig=$2 mf=$3 setup=$4 prog=$5; shift 5
  d=$W/art; rm -rf "$d"; mkdir -p "$d"
  cp "$IN/hc_dict.miz" "$d/"; cp -r "$IN/hc_dict.d/." "$d/"
  case $setup in
    voc) rm "$d/dict/myvoc.voc"; mkfifo "$d/dict/myvoc.voc" ;;
    dno) mkdir -p "$d/prel"; mkfifo "$d/prel/xboole_0.dno" ;;
    miz) rm "$d/hc_dict.miz"; mkfifo "$d/hc_dict.miz" ;;
  esac
  (cd "$d" && MIZFILES=$mf exec "$BIN/$prog" "$@") > "$W/out" 2>&1 &
  pid=$!
  sleep 0.5
  kill -"$sig" $pid
  for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 $pid 2>/dev/null || break; sleep 0.3; done
  hung=; kill -0 $pid 2>/dev/null && { hung=HUNG; kill -KILL $pid; }
  rc=0; wait $pid || rc=$?
  {
    echo "== $n"
    (cd "$d" && find . -type f ! -name '*.miz' ! -path './dict/*' -printf '%P\n' | sort) | while read -r f; do
      echo "$f $(sed -e "s|$mf/|MIZFILES/|g" -e "s|$d|ARTDIR|g" "$d/$f" | sha256sum | cut -c1-16)"; done
    for f in "$d"/*.err; do [ -f "$f" ] && { echo "err:"; cat "$f"; }; done
    echo "console:"; sed -e "s|$mf/|MIZFILES/|g" -e "s|$d|ARTDIR|g" "$W/out" | od -c | sed 's/^[0-7]* *//'
    echo "RC $rc $hung"
  } >> "$OUT"
}
for p in makeenv accom naccom; do
  for s in INT QUIT TERM; do
    case1 ${p}_ini_$s $s "$W/mf_ini" - $p hc_dict
    case1 ${p}_vct_$s $s "$W/mf_vct" - $p hc_dict
  done
  case1 ${p}_vct_s INT "$W/mf_vct" - $p -s hc_dict
  case1 ${p}_voc INT "$W/mf" voc $p hc_dict
  case1 ${p}_voc_s INT "$W/mf" voc $p -s hc_dict
  case1 ${p}_voc_q INT "$W/mf" voc $p -q hc_dict
  case1 ${p}_dno INT "$W/mf" dno $p hc_dict
  case1 ${p}_miz INT "$W/mf" miz $p hc_dict
done
rm -rf "$W"
echo FINISHED

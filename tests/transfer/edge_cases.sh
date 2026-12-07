#!/bin/bash
# Edge cases of transfer.  Inputs: makeenv + exporter (EBIN) of xboole_0
# and counters (the article with .did, .drd and .dpr) against the MIZFILES
# given (the complete one); then each case copies them into a fresh
# directory, changes something, runs BIN/transfer and writes OUT/<case>.txt:
# the console (od -c -v; the directory, BIN and the code addresses of a
# Pascal run-time error dump normalised), RC and the SHA-256 of every
# file under prel/ (plus, for the cases that put files there beforehand,
# what was left of them).
# Usage: BIN=.. EBIN=.. MIZFILES=.. edge_cases.sh MMLDIR SCRATCH OUT
set -u
mml=$1 scr=$2 out=$3
export LC_ALL=C
in=$scr/in
rm -rf "$scr"; mkdir -p "$in" "$out"
for a in xboole_0 counters; do
  (cd "$in" && cp "$mml/$a.miz" . && "$EBIN/makeenv" "$a" > /dev/null 2>&1 &&
   "$EBIN/exporter" -q "$a" > /dev/null 2>&1) || { echo "edge: inputs of $a failed" >&2; exit 2; }
done
# Keeps only what transfer reads (and the .miz) in the input directory.
(cd "$in" && find . -maxdepth 1 -type f ! -name '*.miz' ! -name '*.aco' \
   ! -name '*.dfr' ! -name '*.dco' ! -name '*.dno' ! -name '*.dcl' \
   ! -name '*.did' ! -name '*.drd' ! -name '*.dpr' ! -name '*.def' \
   ! -name '*.the' ! -name '*.sch' -delete)

d=$scr/run
# With MIZFILES empty the programs look for mml.ini next to their own
# executable and print its resolved path (/proc/self/exe), so a BIN given
# through a symlink is normalised in both spellings.
rbin=$(readlink -f "$BIN")
# case NAME SETUP-COMMAND ARGS...: SETUP runs in the fresh directory.
case_() {
  local n=$1 setup=$2; shift 2
  chmod -R u+w "$d" 2>/dev/null; rm -rf "$d"; mkdir -p "$d"; cp "$in"/* "$d/"
  (cd "$d" && eval "$setup")
  local rc=0
  (cd "$d" && timeout 60 "$BIN/transfer" "$@") > "$scr/console" 2>&1 || rc=$?
  chmod -R u+w "$d"
  {
    echo "args: $*"
    echo "console:"; sed -e "s|$d|ARTDIR|g" -e "s|$BIN/|BIN/|g" -e "s|$rbin/|BIN/|g" -e "s|$scr/|SCR/|g" \
      -e 's/\$[0-9A-F]\{16\}/$ADDR/g' "$scr/console" | od -c -v | sed 's/^[0-7]* *//'
    echo "RC $rc"
    if [ -f "$d/prel" ]; then echo "prel (file) $(sha256sum < "$d/prel" | cut -d' ' -f1)"
    elif [ -e "$d/prel" ]; then
      (cd "$d" && find prel -printf '%y %P\n' | sort | while read -r t f; do
        if [ "$t" = f ]; then echo "$f $(sha256sum < "prel/$f" | cut -d' ' -f1)"
        else echo "$f ($t)"; fi; done)
    fi
  } > "$out/$n.txt"
}
half() { local s; s=$(stat -c %s "$1"); truncate -s $((s / 2)) "$1"; }

case_ noarg :
case_ only_p : -p
case_ empty_arg : ""
case_ xboole_0_p : xboole_0 -p
case_ xboole_0_flat : xboole_0
case_ counters_p : counters -p
case_ counters_flat : counters
case_ opt_P : counters -P
case_ opt_slash_p : counters /p
case_ opt_first : -p counters
case_ opt_px : counters -px
case_ opt_q : counters -q
case_ opt_unknown : counters -z
case_ opt_third : counters -z -p
case_ opt_twice : counters -p -p
case_ ext_miz : counters.miz -p
case_ ext_other : counters.xyz -p
case_ subdir 'mkdir sub && mv counters.* sub/' sub/counters -p
case_ badname : a-b -p
case_ nosuch : nosuch -p
case_ uppercase 'for f in counters.*; do mv "$f" "COUNTERS.${f#*.}"; done' COUNTERS -p
MIZFILES= case_ no_mizfiles : counters -p
mkdir -p "$scr/emptymf"
MIZFILES=$scr/emptymf case_ empty_mizfiles : counters -p
for e in aco dfr dco dno dcl did drd dpr def the sch; do
  case_ missing_$e "rm counters.$e" counters -p
done
case_ missing_all_but_aco 'for e in dfr dco dno dcl did drd dpr def the sch; do rm counters.$e; done' counters -p
for e in aco dco dno dfr the; do
  case_ truncated_$e "half counters.$e" counters -p
  case_ empty_$e ": > counters.$e" counters -p
done
case_ existing_prel 'mkdir -p prel/c && head -c 100000 /dev/urandom > prel/c/counters.dco && echo old > prel/c/counters.the && echo keep > prel/c/counters.zzz' counters -p
case_ existing_flat 'mkdir prel && head -c 100000 /dev/urandom > prel/counters.dco && echo keep > prel/counters.zzz' counters
case_ prel_is_file 'echo x > prel' counters
case_ subprel_is_file 'mkdir prel && echo x > prel/c' counters -p
case_ readonly_target 'mkdir -p prel/c && chmod 555 prel/c' counters -p
case_ readonly_existing 'mkdir -p prel/c && echo old > prel/c/counters.dco && chmod 444 prel/c/counters.dco' counters -p
case_ readonly_cwd 'chmod 555 .' counters -p
chmod -R u+w "$d"; rm -rf "$d" "$scr/console"

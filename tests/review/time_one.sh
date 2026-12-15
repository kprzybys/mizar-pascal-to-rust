#!/bin/bash
# Times one review tool on one prepared MML article (step R1.0 of
# docs/PORTING_HISTORY.md): copies <art>.* from INPUTS (default work/chk_inputs) to
# a fresh directory, runs `BIN/TOOL -q art` with a hard limit (TIMEOUT s,
# default 1800, SIGKILL: SIGTERM would make the Pascal tools write a *1255
# error), and appends "tool art rc wall user sys maxrss_kb errlines" to
# OUT/times.tsv (rc "timeout" when killed). The .err is kept as OUT/err/<tool>/<art>.err.
# Usage: BIN=... MIZFILES=... time_one.sh TOOL ART OUT
set -u
export LC_ALL=C
t=$1 a=$2 out=$3
INPUTS=${INPUTS:-$(cd -P "$(dirname "$0")/../.." && pwd)/work/chk_inputs}
TIMEOUT=${TIMEOUT:-1800}
mkdir -p "$out/err/$t" "$out/.work"
d=$(mktemp -d -p "$out/.work" "$t.$a.XXXX")
cp "$INPUTS/$a".* "$d/"
cd "$d"
/usr/bin/time -o time.txt -f '%e %U %S %M' timeout -s KILL "$TIMEOUT" "$BIN/$t" -q "$a" > /dev/null 2>&1
rc=$?
[ $rc = 137 ] && rc=timeout
read -r wall user sys rss < <(tail -1 time.txt)
n=0
if [ -f "$a.err" ]; then n=$(wc -l < "$a.err"); cp "$a.err" "$out/err/$t/$a.err"; fi
printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$t" "$a" "$rc" "$wall" "$user" "$sys" "$rss" "$n" >> "$out/times.tsv"
cd / && rm -rf "$d"

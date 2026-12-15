#!/bin/bash
# Golden master of the addtools (errflag, addfmsg, remflags, chkerr, edtfile,
# prune): step R2.0 of docs/PORTING_HISTORY.md. Interface: tests/addtools/INTERFACE.md.
# Usage: BIN=<dir with the tools> OUT=<dir> [SET=full|fast] run_cases.sh
#   Pascal golden: BIN=work/oracle/newbuild17/bin OUT=work/addtools_golden
#   compare a port: tests/addtools/check.sh full (BIN=...)
# The case list (tests/addtools/gen_cases.py SET) is written to OUT/cases.jsonl;
# each case runs in a fresh directory (tests/addtools/runner.py) and leaves
# OUT/<tool>/<case>/{log,files.txt,files/} and a line in OUT/summary.tsv
# ("tool case rcs effect"; effect 1 = the case changed the article or wrote
# a target different from it, or chkerr exited 1).
# RUNNER=pueue (default for SET=full): PAR shards (default 11) as tasks of
# pueue group PUEUE_GROUP (default addtools, PAR parallel); RUNNER=local runs
# one process. KEEP_FILES=1 (default) copies created/changed files into files/.
# MIZFILES: default work/mizfiles (only mizar.msg through "$MIZFILES/mizar" and
# mml.ini for edtfile are read).
set -eu
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
export REPO LC_ALL=C
D=$REPO/tests/addtools
SET=${SET:-full}
BIN=$(cd "$BIN" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export MIZFILES=${MIZFILES:-$REPO/work/mizfiles}
PAR=${PAR:-11}
[ "$PAR" -le 11 ] || { echo "PAR must be <= 11"; exit 2; }
if [ "$SET" = full ]; then RUNNER=${RUNNER:-pueue}; else RUNNER=${RUNNER:-local}; fi
KEEP=--keep-files; [ "${KEEP_FILES:-1}" = 1 ] || KEEP=
for t in errflag addfmsg remflags chkerr edtfile prune; do
  [ -x "$BIN/$t" ] || { echo "missing $BIN/$t"; exit 2; }
done
find "$OUT" -mindepth 1 -maxdepth 1 \( -name mizf -o -name errflag -o -name addfmsg -o -name remflags \
  -o -name chkerr -o -name edtfile -o -name prune -o -name 'summary*' -o -name 'shard*.log' \) \
  -exec rm -rf {} +
python3 -I "$D/gen_cases.py" "$SET" > "$OUT/cases.jsonl"
echo "cases: $(wc -l < "$OUT/cases.jsonl") ($SET), BIN=$BIN, start $(date +%T)"
if [ "$RUNNER" = pueue ]; then
  G=${PUEUE_GROUP:-addtools}
  pueue group add "$G" 2>/dev/null || true
  pueue parallel "$PAR" --group "$G" > /dev/null
  ids=
  for ((i = 0; i < PAR; i++)); do
    id=$(pueue add --print-task-id --group "$G" --label "addtools $SET $i/$PAR" -- \
      env REPO="$REPO" MIZFILES="$MIZFILES" LC_ALL=C python3 -I "$D/runner.py" \
      "$OUT/cases.jsonl" "$OUT" "$BIN" --shard "$i/$PAR" $KEEP ">" "$OUT/shard$i.log" "2>&1")
    ids="$ids $id"
  done
  pueue wait $ids > /dev/null
  bad=0
  for ((i = 0; i < PAR; i++)); do
    [ -f "$OUT/summary.$i.tsv" ] || { echo "shard $i failed:"; cat "$OUT/shard$i.log"; bad=1; }
  done
  [ $bad = 0 ] || exit 1
  rm -f "$OUT"/shard*.log
else
  PAR=1
  python3 -I "$D/runner.py" "$OUT/cases.jsonl" "$OUT" "$BIN" --shard 0/1 $KEEP
fi
cat "$OUT"/summary.*.tsv | sort > "$OUT/summary.tsv"
rm -f "$OUT"/summary.*.tsv
awk -F'\t' '{n[$1]++; e[$1]+=$4} END {for (t in n) printf "%-9s %5d cases, %5d with effect\n", t, n[t], e[t]}' \
  "$OUT/summary.tsv" | sort
echo "done $(date +%T)"

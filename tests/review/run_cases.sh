#!/bin/bash
# Golden master of the review tools (relprem, chkrprem, relinfer, reliters,
# trivdemo): step R1.0 of work/rest_plan.md. Interface: tests/review/INTERFACE.md.
# Usage: BIN=<dir with the tools> OUT=<dir> SET=<set> run_cases.sh
#   SET (tests/review/gen_cases.py): golden (opts+mutants+edge+sample), full
#   (the reduced list), fast (tracked subset), or one of opts mutants edge sample.
#   Pascal goldens: BIN=work/oracle/newbuild17/bin OUT=work/rev_golden_opts SET=golden
#                   BIN=work/oracle/newbuild17/bin OUT=work/rev_golden_full SET=full
#   compare a port: tests/review/check.sh golden|full (BIN=...)
# Inputs: work/rev_inputs (tests/review/prepare_inputs.sh, run once; the
# environment is made there, not here) and work/chk_inputs (MML articles).
# Each case runs in a fresh directory (tests/review/runner.py) and leaves
# OUT/<tool>/<case>/{log,files.txt,files/}, a line in OUT/summary.tsv
# ("set tool case rcs errlines edtlines codes") and OUT/times.tsv (not compared).
# RUNNER=pueue (default unless SET=fast): the MML cases of sample/full are one
# pueue task each (largest verifier time first), the others PAR shards; group
# PUEUE_GROUP (default review), PAR (default 11, at most 11) parallel.
# RUNNER=local: one process. TIMEOUT per run (s): default 1800.
# MIZFILES: default /home/karol/mizar-refactor/work/mizfiles (the spelling the
# other goldens were made with; it is replaced by $MIZFILES in the records).
set -eu
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
export REPO LC_ALL=C
D=$REPO/tests/review
SET=${SET:-golden}
BIN=$(cd "$BIN" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export MIZFILES=${MIZFILES-/home/karol/mizar-refactor/work/mizfiles}
export TIMEOUT=${TIMEOUT:-1800}
PAR=${PAR:-11}
[ "$PAR" -le 11 ] || { echo "PAR must be <= 11"; exit 2; }
if [ "$SET" = fast ]; then RUNNER=${RUNNER:-local}; else RUNNER=${RUNNER:-pueue}; fi
for t in relprem chkrprem relinfer reliters trivdemo; do
  [ -x "$BIN/$t" ] || { echo "missing $BIN/$t"; exit 2; }
done
find "$OUT" -mindepth 1 -maxdepth 1 \( -name relprem -o -name chkrprem -o -name relinfer -o -name reliters \
  -o -name trivdemo -o -name 'summary*' -o -name 'times*' -o -name 'task*.log' -o -name '.work*' \) \
  -exec rm -rf {} +
python3 -I "$D/gen_cases.py" "$SET" > "$OUT/cases.jsonl"
echo "cases: $(wc -l < "$OUT/cases.jsonl") ($SET), BIN=$BIN, start $(date +%T)"
if [ "$RUNNER" = pueue ]; then
  G=${PUEUE_GROUP:-review}
  pueue group add "$G" 2>/dev/null || true
  pueue parallel "$PAR" --group "$G" > /dev/null
  # task list: "indices" per line; heavy (MML) cases alone, largest first
  python3 -I - "$OUT/cases.jsonl" "$REPO/work/verifier_golden/results.tsv" "$PAR" > "$OUT/tasks.txt" <<'EOF'
import json, sys
cases = [json.loads(l) for l in open(sys.argv[1])]
vt = {}
try:
    for l in open(sys.argv[2]):
        f = l.split("\t")
        vt[f[0]] = float(f[4])
except OSError:
    pass
par = int(sys.argv[3])
heavy = [i for i, c in enumerate(cases) if c["set"] in ("sample", "full")]
light = [i for i, c in enumerate(cases) if c["set"] not in ("sample", "full")]
heavy.sort(key=lambda i: -vt.get(cases[i]["art"], 0))
for i in heavy:
    print(i)
for k in range(par):
    part = light[k::par]
    if part:
        print(",".join(map(str, part)))
EOF
  ids=
  n=0
  while read -r idx; do
    id=$(pueue add --print-task-id --group "$G" --label "review $SET $n" -- \
      env REPO="$REPO" MIZFILES="$MIZFILES" TIMEOUT="$TIMEOUT" LC_ALL=C python3 -I "$D/runner.py" \
      "$OUT/cases.jsonl" "$OUT" "$BIN" --cases "$idx" ">" "$OUT/task$n.log" "2>&1")
    ids="$ids $id"
    n=$((n + 1))
  done < "$OUT/tasks.txt"
  echo "$n pueue tasks in group $G: $(echo $ids | cut -d' ' -f1)..$(echo $ids | awk '{print $NF}')"
  pueue wait $ids > /dev/null || true
  bad=0
  n=0
  while read -r idx; do
    [ -f "$OUT/summary.c${idx%%,*}.tsv" ] || { echo "task $n ($idx) failed:"; cat "$OUT/task$n.log"; bad=1; }
    n=$((n + 1))
  done < "$OUT/tasks.txt"
  [ $bad = 0 ] || exit 1
  rm -f "$OUT"/task*.log "$OUT/tasks.txt"
else
  python3 -I "$D/runner.py" "$OUT/cases.jsonl" "$OUT" "$BIN" --shard 0/1
fi
cat "$OUT"/summary.*.tsv | sort > "$OUT/summary.tsv.tmp"
cat "$OUT"/times.*.tsv | sort > "$OUT/times.tsv.tmp"
rm -f "$OUT"/summary.*.tsv "$OUT"/times.*.tsv
mv "$OUT/summary.tsv.tmp" "$OUT/summary.tsv"
mv "$OUT/times.tsv.tmp" "$OUT/times.tsv"
# per set and tool: cases, with non-empty .err, with non-empty .edt, timeouts
awk -F'\t' '{k=$1" "$2; n[k]++; if ($5!="-" && $5>0) e[k]++; if ($6!="-" && $6>0) x[k]++;
  if ($4 ~ /timeout/) to[k]++}
  END {for (k in n) printf "%-18s %5d cases, %5d .err, %4d .edt, %3d timeouts\n", k, n[k], e[k], x[k], to[k]}' \
  "$OUT/summary.tsv" | sort
echo "done $(date +%T)"

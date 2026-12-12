#!/bin/bash
# Golden master of the environment and vocabulary tools (envget, irrvoc,
# irrths, tokenizer, findvoc, listvoc, checkvoc): step R4.0 of
# work/rest_plan.md. Interface: tests/envtools/INTERFACE.md.
# Usage: BIN=<dir with the tools> OUT=<dir> SET=<set> run_cases.sh
#   SET (tests/envtools/gen_cases.py): golden (mml+opts+edge+vocab+vopts),
#   fast (tracked subset), or one of mml opts edge vocab vopts.
#   Pascal golden: BIN=work/oracle/newbuild17/bin OUT=work/envtools_golden SET=golden
#   compare a port: tests/envtools/check.sh golden (BIN=...)
# Inputs: work/env_inputs (tests/envtools/prepare_inputs.sh); MIZFILES.
# Each case runs in a fresh directory (tests/review/runner.py) and leaves
# OUT/<tool>/<case>/{log,files.txt,files/}, a line in OUT/summary.tsv
# ("set tool case rcs errlines edtlines codes") and OUT/times.tsv (not
# compared). At the end, per set and tool: cases, cases with a non-zero
# exit code, with a non-empty .err, with a non-empty output file (created or
# changed, any kind), with stdout of the last step longer than the banner.
# RUNNER=pueue (default unless SET=fast): PAR shards in group PUEUE_GROUP
# (default r4), PAR (default 11, at most 11). RUNNER=local: one process.
# TIMEOUT per run (s): default 600.
set -eu
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
export REPO LC_ALL=C
D=$REPO/tests/envtools
R=$REPO/tests/review
SET=${SET:-golden}
BIN=$(cd "$BIN" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export MIZFILES=${MIZFILES-/home/karol/mizar-refactor/work/mizfiles}
export ENV_INPUTS=${ENV_INPUTS:-$REPO/work/env_inputs}
export TIMEOUT=${TIMEOUT:-600}
PAR=${PAR:-11}
[ "$PAR" -le 11 ] || { echo "PAR must be <= 11"; exit 2; }
if [ "$SET" = fast ]; then RUNNER=${RUNNER:-local}; else RUNNER=${RUNNER:-pueue}; fi
TOOLS="envget irrvoc irrths tokenizer findvoc listvoc checkvoc"
for t in $TOOLS; do
  [ -x "$BIN/$t" ] || { echo "missing $BIN/$t"; exit 2; }
done
for t in $TOOLS; do rm -rf "$OUT/$t"; done
find "$OUT" -mindepth 1 -maxdepth 1 \( -name 'summary*' -o -name 'times*' -o -name 'task*.log' -o -name '.work*' \) \
  -exec rm -rf {} +
python3 -I "$D/gen_cases.py" "$SET" > "$OUT/cases.jsonl"
echo "cases: $(wc -l < "$OUT/cases.jsonl") ($SET), BIN=$BIN, start $(date +%T)"
if [ "$RUNNER" = pueue ]; then
  G=${PUEUE_GROUP:-r4}
  pueue group add "$G" 2>/dev/null || true
  pueue parallel "$PAR" --group "$G" > /dev/null
  ids=
  for n in $(seq 0 $((PAR - 1))); do
    id=$(pueue add --print-task-id --group "$G" --label "envtools $SET $n" -- \
      env REPO="$REPO" MIZFILES="$MIZFILES" ENV_INPUTS="$ENV_INPUTS" TIMEOUT="$TIMEOUT" LC_ALL=C python3 -I "$R/runner.py" \
      "$OUT/cases.jsonl" "$OUT" "$BIN" --shard "$n/$PAR" ">" "$OUT/task$n.log" "2>&1")
    ids="$ids $id"
  done
  echo "$PAR pueue tasks in group $G: $(echo $ids | cut -d' ' -f1)..$(echo $ids | awk '{print $NF}')"
  pueue wait $ids > /dev/null || true
  bad=0
  for n in $(seq 0 $((PAR - 1))); do
    [ -f "$OUT/summary.$n.tsv" ] || { echo "task $n failed:"; cat "$OUT/task$n.log"; bad=1; }
  done
  [ $bad = 0 ] || exit 1
  rm -f "$OUT"/task*.log
else
  python3 -I "$R/runner.py" "$OUT/cases.jsonl" "$OUT" "$BIN" --shard 0/1
fi
cat "$OUT"/summary.*.tsv | sort > "$OUT/summary.tsv.tmp"
cat "$OUT"/times.*.tsv | sort > "$OUT/times.tsv.tmp"
rm -f "$OUT"/summary.*.tsv "$OUT"/times.*.tsv
mv "$OUT/summary.tsv.tmp" "$OUT/summary.tsv"
mv "$OUT/times.tsv.tmp" "$OUT/times.tsv"
python3 -I - "$OUT" <<'PY'
import os, re, sys
out = sys.argv[1]
st = {}
for l in open(os.path.join(out, "summary.tsv")):
    s, t, n, rcs, e = l.split("\t")[:5]
    k = st.setdefault((s, t), [0, 0, 0, 0, 0])
    k[0] += 1
    k[1] += any(r != "0" for r in rcs.split(","))
    k[2] += e != "-" and int(e) > 0
    ft = open(os.path.join(out, t, n, "files.txt")).read().splitlines()
    k[3] += any(re.match(r"[+~] \S+ \S+ [1-9]", x) for x in ft)
    log = open(os.path.join(out, t, n, "log"), "rb").read()
    m = re.findall(rb"-- stdout \((\d+) bytes\)", log)
    k[4] += bool(m) and int(m[-1]) > 130
for (s, t), k in sorted(st.items()):
    print("%-6s %-10s %5d cases, %5d rc<>0, %5d .err, %5d out files, %5d stdout" % (s, t, *k))
PY
echo "done $(date +%T)"

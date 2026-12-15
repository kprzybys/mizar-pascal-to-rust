#!/bin/bash
# Golden master of the last seven Pascal programs (constr, replthls,
# lisppars, msplit, commextr, mglue, createvd): step R6.0 of
# docs/PORTING_HISTORY.md. Interface: tests/r6tools/INTERFACE.md.
# Usage: BIN=<dir with the tools> OUT=<dir> SET=<set> run_cases.sh
#   SET (tests/r6tools/gen_cases.py): golden (art+opts+edge+lib), fast
#   (tracked subset), or one of art opts edge lib.
#   Pascal golden: BIN=work/oracle/newbuild17/bin OUT=work/r6_golden SET=golden
#   compare a port: tests/r6tools/check.sh golden (BIN=...)
# Inputs: work/r6_inputs (tests/r6tools/prepare_inputs.sh); MIZFILES.
# Each case runs in a fresh directory (tests/review/runner.py) and leaves
# OUT/<tool>/<case>/{log,files.txt,files/}, a line in OUT/summary.tsv
# ("set tool case rcs errlines edtlines codes") and OUT/times.tsv (not
# compared). At the end, per set and tool: cases, cases with a non-zero
# exit code, with a non-empty .err, with a non-empty output file (created or
# changed, any kind), with stdout of the last step longer than the banner.
# PAR (default 10, at most 10) shards run at the same time (one runner.py
# process each); PAR=1 runs everything in one process. TIMEOUT per run (s):
# default 300.
set -eu
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
export REPO LC_ALL=C
D=$REPO/tests/r6tools
R=$REPO/tests/review
SET=${SET:-golden}
: "${BIN:?BIN=<dir with the tools> is required}"
BIN=$(cd "$BIN" && pwd)
OUT=${OUT:-$REPO/work/r6_out}
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export MIZFILES=${MIZFILES:-$REPO/work/mizfiles}
export R6_INPUTS=${R6_INPUTS:-$REPO/work/r6_inputs}
export TIMEOUT=${TIMEOUT:-300}
PAR=${PAR:-10}
[ "$PAR" -le 10 ] || { echo "PAR must be <= 10"; exit 2; }
TOOLS="constr replthls lisppars msplit commextr mglue createvd"
for t in $TOOLS; do
  [ -x "$BIN/$t" ] || { echo "missing $BIN/$t"; exit 2; }
done
for t in $TOOLS; do rm -rf "$OUT/$t"; done
find "$OUT" -mindepth 1 -maxdepth 1 \( -name 'summary*' -o -name 'times*' -o -name 'task*.log' -o -name '.work*' \) \
  -exec rm -rf {} +
python3 -I "$D/gen_cases.py" "$SET" > "$OUT/cases.jsonl"
echo "cases: $(wc -l < "$OUT/cases.jsonl") ($SET), BIN=$BIN, start $(date +%T)"
if [ "$PAR" -gt 1 ]; then
  pids=
  for n in $(seq 0 $((PAR - 1))); do
    python3 -I "$R/runner.py" "$OUT/cases.jsonl" "$OUT" "$BIN" --shard "$n/$PAR" \
      > "$OUT/task$n.log" 2>&1 &
    pids="$pids $!"
  done
  bad=0
  for p in $pids; do wait "$p" || bad=1; done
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

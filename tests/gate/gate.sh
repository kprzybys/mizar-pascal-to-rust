#!/bin/bash
# Acceptance gate for changes to main (speed work) against the faithful
# release v1.0.0: is the candidate still correct, and is it faster?
# See VERIFICATION.md, "Acceptance gate for changes after v1.0.0".
#
# Usage: gate.sh CANDIDATE_BINDIR [--quick|--full] [--out DIR] [--budget S]
#                [--retry-timeouts]
#   CANDIDATE_BINDIR  makeenv, verifier, relprem (and chktest, else $CHKTEST)
#                     built from this tree (make pgo for the speed class)
#   --quick           small article lists (tests/gate/quick_*.txt), < 5 min
#   --full            the whole MML (default); about 30-40 steps of < 5 min
#   --out DIR         work and result directory (default
#                     $GATE_RUNS/<commit>-<mode>); a second call with the
#                     same DIR continues with the steps not yet run
#   --budget S        stop before a step that would end after S seconds
#                     (exit 75: call again); without it every step runs
#   --retry-timeouts  run again only what timed out (whole class-1 steps,
#                     single items of the other steps), with GATE_RETRY_JOBS
#                     (4) parallel items, then write the receipt again
# Classes (each step is one process group under `timeout 295`):
#   1 ./test.sh in this tree, one step per test (TEST_ONLY), and
#     tests/minimml/check.sh with the candidate; run one after the other,
#     before the other classes
#   2 makeenv + verifier on the MML: 0 errors in every article
#   3 chktest: every mutant's verdict against the v1.0.0 (= Pascal) records
#   4 relprem: the "unnecessary reference" reports against a v1.0.0 run
#   5 user cycles (perf, pinned), makeenv + verifier, v1.0.0 PGO vs candidate
# A strengthening (a mutant v1.0.0 rejects and the candidate accepts, a new
# relprem report) blocks the gate unless listed in tests/gate/reviewed.tsv.
# A timeout is not a failure: the verdict is then "INCONCLUSIVE (timeout)"
# (unless something failed for real) and --retry-timeouts completes it.
# Output: OUT/report.txt, OUT/receipt.json; exit 0 = PASS, 1 = FAIL,
# 3 = INCONCLUSIVE (timeout), 75 = steps pending (--budget), 2 = usage or
# setup error.
#
# Settings (environment, or tests/gate/local.env, which is not committed):
#   MIZFILES          the Mizar library of the baselines (required)
#   GATE_SPEED_BASE   v1.0.0 programs built with `make pgo` (required)
#   GATE_BASE_BIN     v1.0.0 programs for the relprem baseline fill-in
#                     (default GATE_SPEED_BASE)
#   GATE_CHK_BASE     run_chktest.sh output of v1.0.0 or of pure Pascal
#                     (equal, VERIFICATION.md) (required)
#   GATE_VER_BASE     run_verifier.sh output of v1.0.0 (optional; output
#                     files that differ are reported, they do not block)
#   GATE_REL_BASE     run_relprem.sh output of v1.0.0 (optional)
#   GATE_CACHE        baseline results the gate makes itself (default
#                     ~/.cache/p2r-gate)
#   GATE_RUNS         default parent of OUT (default ~/p2r-gate-runs)
#   GATE_JOBS (16), GATE_SCALE (1.5: multiplies the time estimates of
#   tests/gate/weights.tsv), GATE_SPEED_CORES (2-15),
#   GATE_SPEED_MAX_REGRESS (0.10), GATE_SPEED_MIN_GAIN (0.02),
#   GATE_ALLOW_SKIPPED=1 (skipped tests in ./test.sh do not fail class 1),
#   GATE_L1_MIZFILES (passed to ./test.sh as TEST_MIZFILES)
set -eu
export LC_ALL=C
HERE=$(cd "$(dirname "$0")" && pwd)
SELF=$HERE/$(basename "$0")
ROOT=$(cd "$HERE/../.." && pwd)
export ROOT HERE
[ -f "$HERE/local.env" ] && . "$HERE/local.env"
ITEM_TIMEOUT=280
STEP_TIMEOUT=295

py() { uv run --no-project --quiet python "$HERE/gate.py" "$@"; }
sums() { (cd "$1" && find . -type f ! -name '*.out' -print0 | sort -z | xargs -0 -r sha256sum); }
now() { date +%s%N; }
secs() { printf '%d.%02d' $(( ($2 - $1) / 1000000000 )) $(( ($2 - $1) / 10000000 % 100 )); }

# One item of a part: gate.sh --item KIND ARTICLE K N (OUT, BIN, CHKTEST,
# MIZFILES, GATE_BASE_BIN, GATE_CACHE in the environment)
item() {
  local kind=$1 a=$2 k=$3 n=$4 bin=$BIN dst=$OUT/$1 d me rc errs t0 t1
  if [ "$kind" = relbase ]; then bin=$GATE_BASE_BIN; dst=$GATE_CACHE/relbase; fi
  d=$OUT/tmp/$kind-$a-$k
  rm -rf "$d"; mkdir -p "$d" "$dst/res"
  cp "$MIZFILES/mml/$a.miz" "$d/"
  cd "$d"
  t0=$(now)
  me=0
  timeout -k 10 $ITEM_TIMEOUT "$bin/makeenv" "$a" > makeenv.out 2>&1 || me=$?
  rc=-
  if [ "$me" = 0 ]; then
    rc=0
    case $kind in
      ver) timeout -k 10 $ITEM_TIMEOUT "$bin/verifier" -q "$a" > prog.out 2>&1 || rc=$? ;;
      chk) CHKTEST_SHARD=$k/$n timeout -k 10 $ITEM_TIMEOUT "$CHKTEST" -q "$a" > prog.out 2>&1 || rc=$? ;;
      rel) RELPREM_SHARD=$k/$n timeout -k 10 $ITEM_TIMEOUT "$bin/relprem" -q "$a" > prog.out 2>&1 || rc=$? ;;
      relbase) timeout -k 10 $ITEM_TIMEOUT "$bin/relprem" -q "$a" > prog.out 2>&1 || rc=$? ;;
    esac
  fi
  t1=$(now)
  errs=$(cat "$a.err" 2>/dev/null | wc -l)
  case $kind in
    ver) mkdir -p "$dst/sums"; sums "$d" > "$dst/sums/$a.sha256" ;;
    chk) mkdir -p "$dst/keep"
         cp "$a.chk" "$dst/keep/$a.${k}of$n.chk" 2>/dev/null || : > "$dst/keep/$a.${k}of$n.chk"
         cp "$a.err" "$dst/keep/$a.${k}of$n.err" 2>/dev/null || true ;;
    rel|relbase) mkdir -p "$dst/err"
         cp "$a.err" "$dst/err/$a.${k}of$n.err" 2>/dev/null || : > "$dst/err/$a.${k}of$n.err" ;;
  esac
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$kind" "$a" "$k" "$n" "$me" "$rc" "$errs" \
    "$(secs "$t0" "$t1")" > "$dst/res/$a.${k}of$n.tsv"
  cd /; rm -rf "$d"
}

# Speed of one article on core C: gate.sh --speed ARTICLE C. Writes
# OUT/spd/ARTICLE.tsv: article; the minimum over 3 rounds of the user cycles
# of makeenv + verifier, for the base and the candidate; the same for the
# verifier alone; the minimum of the user instructions of makeenv + verifier
# (nearly the same in every round: a check of the cycles). Base and
# candidate alternate on the same core.
counts() { # counts CORE DIR PROGRAM ARGS: "cycles instructions", or "fail"
  local c=$1 d=$2 r=0; shift 2
  (cd "$d" && perf stat -x, -e cycles:u,instructions:u -o perf.txt -- taskset -c "$c" "$@" \
     > /dev/null 2>&1) || r=$?
  if [ "$r" != 0 ]; then echo fail; return; fi
  echo "$(grep ',cycles' "$d/perf.txt" | cut -d, -f1) $(grep ',instructions' "$d/perf.txt" | cut -d, -f1)"
}
speed() {
  local a=$1 c=$2 d s round e v b
  d=$OUT/tmp/spd-$a
  declare -A best bestv besti
  rm -rf "$d"
  for s in base cand; do mkdir -p "$d/$s"; cp "$MIZFILES/mml/$a.miz" "$d/$s/"; done
  for round in 1 2 3; do
    for s in base cand; do
      b=$BIN; [ $s = base ] && b=$GATE_SPEED_BASE
      e=$(counts "$c" "$d/$s" "$b/makeenv" "$a")
      v=$(counts "$c" "$d/$s" "$b/verifier" -q "$a")
      if [ "$e" = fail ] || [ "$v" = fail ] || [ -s "$d/$s/$a.err" ]; then
        echo "$a fail $s round $round" > "$OUT/spd/$a.tsv"; rm -rf "$d"; return
      fi
      set -- $e $v  # cycles, instructions of makeenv; of the verifier
      if [ -z "${best[$s]:-}" ] || [ $(($1 + $3)) -lt "${best[$s]}" ]; then best[$s]=$(($1 + $3)); fi
      if [ -z "${bestv[$s]:-}" ] || [ "$3" -lt "${bestv[$s]}" ]; then bestv[$s]=$3; fi
      if [ -z "${besti[$s]:-}" ] || [ $(($2 + $4)) -lt "${besti[$s]}" ]; then besti[$s]=$(($2 + $4)); fi
    done
  done
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$a" "${best[base]}" "${best[cand]}" "${bestv[base]}" \
    "${bestv[cand]}" "${besti[base]}" "${besti[cand]}" > "$OUT/spd/$a.tsv"
  rm -rf "$d"
}

case "${1:-}" in
  --item) shift; item "$@"; exit 0 ;;
  --speed) shift; speed "$@"; exit 0 ;;
esac

# ------------------------------------------------------------------ setup
[ $# -ge 1 ] || { sed -n '5,21p' "$SELF"; exit 2; }
BIN=$(cd "$1" && pwd); shift
MODE=full OUT= BUDGET= RETRY=0
while [ $# -gt 0 ]; do
  case $1 in
    --quick) MODE=quick ;;
    --full) MODE=full ;;
    --out) OUT=$2; shift ;;
    --budget) BUDGET=$2; shift ;;
    --retry-timeouts) RETRY=1 ;;
    *) echo "gate.sh: unknown argument $1" >&2; exit 2 ;;
  esac
  shift
done
: "${MIZFILES:?MIZFILES must be set (or tests/gate/local.env)}"
: "${GATE_SPEED_BASE:?GATE_SPEED_BASE must be set (v1.0.0 built with make pgo)}"
: "${GATE_CHK_BASE:?GATE_CHK_BASE must be set (chktest baseline)}"
GATE_BASE_BIN=${GATE_BASE_BIN:-$GATE_SPEED_BASE}
GATE_CACHE=${GATE_CACHE:-$HOME/.cache/p2r-gate}
GATE_RUNS=${GATE_RUNS:-$HOME/p2r-gate-runs}
GATE_JOBS=${GATE_JOBS:-16} GATE_SCALE=${GATE_SCALE:-1.5} GATE_SPEED_CORES=${GATE_SPEED_CORES:-2-15}
GATE_SPEED_MAX_REGRESS=${GATE_SPEED_MAX_REGRESS:-0.10} GATE_SPEED_MIN_GAIN=${GATE_SPEED_MIN_GAIN:-0.02}
GATE_VER_BASE=${GATE_VER_BASE:-} GATE_REL_BASE=${GATE_REL_BASE:-}
if [ -x "$BIN/chktest" ]; then CHKTEST=$BIN/chktest; fi
: "${CHKTEST:?no chktest in CANDIDATE_BINDIR; set CHKTEST (cargo build --release -p mizar-kernel --bin chktest)}"
CHKTEST=$(cd "$(dirname "$CHKTEST")" && pwd)/$(basename "$CHKTEST")
for p in makeenv verifier relprem; do
  [ -x "$BIN/$p" ] || { echo "gate.sh: no $BIN/$p" >&2; exit 2; }
  [ -x "$GATE_SPEED_BASE/$p" ] || { echo "gate.sh: no $GATE_SPEED_BASE/$p" >&2; exit 2; }
done
mkdir -p "$GATE_CACHE"
GATE_CACHE=$(cd "$GATE_CACHE" && pwd)
# Can the candidate split one article into several runs?
CAND_SHARDS=0
if CHKTEST_SHARD=x "$CHKTEST" 2>&1 | grep -q CHKTEST_SHARD &&
   RELPREM_SHARD=x "$BIN/relprem" 2>&1 | grep -q RELPREM_SHARD; then CAND_SHARDS=1; fi
COMMIT=$(git -C "$ROOT" rev-parse HEAD)
CLEAN=yes; [ -z "$(git -C "$ROOT" status --porcelain)" ] || CLEAN=no
OUT=${OUT:-$GATE_RUNS/$(git -C "$ROOT" rev-parse --short=12 HEAD)-$MODE}
mkdir -p "$OUT/steps" "$OUT/ver" "$OUT/chk" "$OUT/rel" "$OUT/spd" "$OUT/tmp"
OUT=$(cd "$OUT" && pwd)
export MIZFILES BIN CHKTEST OUT GATE_SPEED_BASE GATE_BASE_BIN GATE_CHK_BASE GATE_VER_BASE \
  GATE_REL_BASE GATE_CACHE GATE_JOBS GATE_SCALE GATE_SPEED_CORES GATE_SPEED_MAX_REGRESS \
  GATE_SPEED_MIN_GAIN CAND_SHARDS

binsums() { # binsums DIR [CHKTEST]: JSON object program -> sha256
  local d=$1 ck=${2:-} p first=1
  printf '{'
  for p in makeenv verifier relprem chktest; do
    local f=$d/$p; [ $p = chktest ] && [ -n "$ck" ] && f=$ck
    [ -f "$f" ] || continue
    [ $first = 1 ] || printf ', '
    printf '"%s": "%s"' "$p" "$(sha256sum < "$f" | cut -d' ' -f1)"; first=0
  done
  printf '}'
}
META=$(cat <<EOF
{"commit": "$COMMIT", "clean_tree": "$CLEAN", "mode": "$MODE",
 "candidate_bindir": "$BIN", "candidate_chktest": "$CHKTEST",
 "candidate_binaries_sha256": $(binsums "$BIN" "$CHKTEST"),
 "candidate_can_shard": $CAND_SHARDS,
 "speed_base_bindir": "$GATE_SPEED_BASE", "speed_base_binaries_sha256": $(binsums "$GATE_SPEED_BASE"),
 "relprem_base_fill_bindir": "$GATE_BASE_BIN",
 "mizfiles": "$MIZFILES", "chktest_base": "$GATE_CHK_BASE", "verifier_base": "$GATE_VER_BASE",
 "relprem_base": "$GATE_REL_BASE", "cache": "$GATE_CACHE", "level1_mizfiles": "${GATE_L1_MIZFILES:-}",
 "jobs": $GATE_JOBS, "estimate_scale": $GATE_SCALE, "speed_cores": "$GATE_SPEED_CORES",
 "speed_max_regress": $GATE_SPEED_MAX_REGRESS, "speed_min_gain": $GATE_SPEED_MIN_GAIN,
 "host": "$(hostname)"}
EOF
)
if [ -f "$OUT/meta.json" ]; then
  # continuing: the same candidate and tree
  if [ "$(printf '%s' "$META" | sha256sum)" != "$(sha256sum < "$OUT/meta.json")" ]; then
    echo "gate.sh: $OUT was started with another candidate, tree or settings;" >&2
    echo "  use another --out, or remove $OUT" >&2
    exit 2
  fi
else
  printf '%s' "$META" > "$OUT/meta.json"
  echo "gate: planning $MODE run in $OUT"
  py plan "$OUT" "$MODE"
fi

# ------------------------------------------------------------------ steps
START=$(date +%s)
step_cmd() {
  case $1 in
    l1-minimml) echo "BIN=$BIN CHKTEST=$CHKTEST nice $ROOT/tests/minimml/check.sh" ;;
    l1-*) echo "cd $ROOT && TEST_ONLY=${1#l1-} TEST_TIMEOUT=285 TEST_MIZFILES=${GATE_L1_MIZFILES:-} nice ./test.sh" ;;
    spd-*) echo "nice $SELF --speed ARTICLE CORE, for each line of $OUT/parts/$1.txt" ;;
    *) echo "nice xargs -P $GATE_JOBS -L1 $SELF --item < $OUT/parts/$1.txt" ;;
  esac
}
# run_step STEP [ITEMS JOBS]: ITEMS replaces the step's part (a retry)
run_step() {
  local step=$1 items=${2:-$OUT/parts/$1.txt} jobs=${3:-$GATE_JOBS} t0 rc=0
  step_cmd "$step" > "$OUT/steps/$step.cmd"
  [ -n "${2:-}" ] && echo "retry: xargs -P $jobs over $items" >> "$OUT/steps/$step.cmd"
  t0=$(now)
  case $step in
    l1-minimml) BIN=$BIN CHKTEST=$CHKTEST timeout -k 10 $STEP_TIMEOUT nice "$ROOT/tests/minimml/check.sh" \
                  > "$OUT/steps/$step.log" 2>&1 || rc=$? ;;
    l1-*) (cd "$ROOT" && TEST_ONLY=${step#l1-} TEST_TIMEOUT=285 TEST_MIZFILES=${GATE_L1_MIZFILES:-} \
             timeout -k 10 $STEP_TIMEOUT nice ./test.sh) > "$OUT/steps/$step.log" 2>&1 || rc=$? ;;
    spd-*)
      local cores=() c a i=0 pids=()
      IFS=, read -ra parts <<< "$GATE_SPEED_CORES"
      for c in "${parts[@]}"; do
        if [[ $c == *-* ]]; then cores+=($(seq "${c%-*}" "${c#*-}")); else cores+=("$c"); fi
      done
      while read -r _ a _ _; do
        timeout -k 10 $STEP_TIMEOUT nice "$SELF" --speed "$a" "${cores[$i]}" < /dev/null &
        pids+=($!); i=$((i + 1))
      done < "$items"
      for p in "${pids[@]}"; do wait "$p" || rc=$?; done ;;
    *) timeout -k 10 $STEP_TIMEOUT nice xargs -P "$jobs" -L1 "$SELF" --item \
         < "$items" >> "$OUT/steps/$step.log" 2>&1 || rc=$? ;;
  esac
  printf '%s %s\n' "$rc" "$(secs "$t0" "$(now)")" > "$OUT/steps/$step.rc"
  echo "gate: $step rc=$rc $(cut -d' ' -f2 "$OUT/steps/$step.rc") s"
}

if [ $RETRY = 1 ]; then
  # gate.py retry writes OUT/retry/<step>.txt: the items of the step that
  # timed out or have no result (for a class-1 step: the whole step)
  rm -rf "$OUT/retry"; mkdir -p "$OUT/retry"
  py retry "$OUT"
  for f in "$OUT"/retry/*.txt; do
    [ -e "$f" ] || continue
    step=$(basename "$f" .txt)
    mv "$OUT/steps/$step.rc" "$OUT/steps/$step.rc.timeout" 2>/dev/null || true
    case $step in
      l1-*) run_step "$step" < /dev/null ;;
      *) run_step "$step" "$f" "${GATE_RETRY_JOBS:-4}" < /dev/null ;;
    esac
  done
fi

# Steps in the order of plan.tsv, one at a time: class 1 first, so that its
# time limits are not shared with the parallel items of classes 2-4.
pending=0
while IFS=$'\t' read -r step cls n est; do
  [ "$step" = step ] && continue
  [ -f "$OUT/steps/$step.rc" ] && continue
  if [ -n "$BUDGET" ]; then
    if [ $(( $(date +%s) - START + est )) -gt "$BUDGET" ]; then pending=1; break; fi
  fi
  run_step "$step" < /dev/null
done < "$OUT/plan.tsv"
rm -rf "$OUT/tmp"; mkdir -p "$OUT/tmp"

rc=0
py finalize "$OUT" || rc=$?
if [ $pending = 1 ]; then echo "gate: steps pending, call again with the same arguments"; exit 75; fi
[ $rc = 3 ] && echo "gate: some steps timed out; call again with --retry-timeouts"
exit $rc

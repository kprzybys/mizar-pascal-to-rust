#!/bin/bash
# Speed benchmark of the verifier: compares builds on a fixed set of MML articles.
# Each article runs on its own physical core; every build runs RUNS times per article
# (order rotated), the best time counts. The .err of all builds must be identical.
# Usage: MIZFILES=... bench.sh NAME=BINDIR [NAME=BINDIR ...]
#   e.g. bench.sh base=$HOME/p2r-bench/bins/faithful-1.0 new=./bin [pas=<pure Pascal bin>]
#   The first build is the baseline of the ratios.
# Env: ARTS (article list), CORES (physical cores to use), RUNS (default 2), OUT.
set -u
export LC_ALL=C
: "${MIZFILES:?MIZFILES is required}"
[ $# -gt 0 ] || { echo "usage: MIZFILES=... bench.sh name=bindir ..."; exit 2; }
ARTS=${ARTS:-"abcmiz_0 c0sp2 diff_3 fomodel1 glib_016 hilbasis jordan13 lopban_8 mesfunc9 number12 poset_2 scmfsa_x topdim_2 funct_1 relat_1 vectsp_1"}
CORES=${CORES:-"2 3 4 5 6 7 8 9 10 11 12 13"}
RUNS=${RUNS:-2}; OUT=${OUT:-$(mktemp -d)}
NAMES=(); declare -A BIN
for nb in "$@"; do n=${nb%%=*}; BIN[$n]=$(cd "${nb#*=}" && pwd); NAMES+=("$n"); done
mkdir -p "$OUT/w" "$OUT/cores"; : > "$OUT/times.tsv"
run() { local a=$1 core=$2 r b B d
  for r in $(seq 1 "$RUNS"); do
    local order=("${NAMES[@]}"); [ $((r % 2)) = 0 ] && order=($(printf '%s\n' "${NAMES[@]}" | tac))
    for b in "${order[@]}"; do B=${BIN[$b]}; d=$OUT/w/$a-$b-$r; mkdir -p "$d"; cp "$MIZFILES/mml/$a.miz" "$d/"
      ( cd "$d"; taskset -c "$core" "$B/makeenv" "$a" >/dev/null 2>&1
        t0=$(date +%s.%N); /usr/bin/time -f %M -o rss taskset -c "$core" "$B/verifier" -q "$a" >/dev/null 2>&1; rc=$?
        t1=$(date +%s.%N)
        printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$a" "$b" "$(echo "$t1 - $t0" | bc)" "$rc" "$(tail -1 rss)" \
          "$(sha256sum < "$a.err" | cut -c1-12)" >> "$OUT/times.tsv" )
      rm -rf "$d"
    done
  done; rm -f "$OUT/cores/$core"; }
for a in $ARTS; do
  while :; do for c in $CORES; do [ -e "$OUT/cores/$c" ] || { touch "$OUT/cores/$c"; break 2; }; done; sleep 0.2; done
  run "$a" "$c" &
done; wait
python3 -I - "$OUT/times.tsv" "${NAMES[@]}" <<'EOF'
import sys, collections
f, names = sys.argv[1], sys.argv[2:]
t = collections.defaultdict(list); rss = {}; sha = collections.defaultdict(set); rcs = collections.defaultdict(set)
for l in open(f):
    a, b, s, rc, m, h = l.rstrip("\n").split("\t")
    t[a, b].append(float(s)); rss[a, b] = int(m); sha[a].add(h); rcs[a].add(rc)
arts = sorted({a for a, _ in t})
base = names[0]
print("%-10s" % "article" + "".join("%9s" % n for n in names) + "".join("%9s" % ("x " + n) for n in names[1:]) + "  err")
tot = collections.Counter(); bad = 0
for a in arts:
    best = {n: min(t[a, n]) for n in names}
    for n in names: tot[n] += best[n]
    ok = len(sha[a]) == 1 and len(rcs[a]) == 1
    bad += not ok
    print("%-10s" % a + "".join("%9.2f" % best[n] for n in names)
          + "".join("%9.2f" % (best[base] / best[n]) for n in names[1:]) + ("  same" if ok else "  DIFF"))
print("%-10s" % "SUM" + "".join("%9.2f" % tot[n] for n in names) + "".join("%9.2f" % (tot[base] / tot[n]) for n in names[1:]))
print("max RSS MB: " + ", ".join("%s %d" % (n, max(rss[a, n] for a in arts) // 1024) for n in names))
print("bench: %s" % ("all .err and exit codes equal" if bad == 0 else "%d article(s) differ" % bad))
sys.exit(1 if bad else 0)
EOF

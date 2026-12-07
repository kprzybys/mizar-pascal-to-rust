#!/bin/bash
# Golden master for transfer (driver stage, step 0c).
# Usage: BIN=<dir with transfer> OUT=<dir> transfer_golden.sh
#   EBIN=<dir with makeenv, exporter> (default BIN)
#   PART=all|chain|edge (default all); LIMIT=N: only the first N articles
#   of the chain (a prefix of the order, so closed under dependencies);
#   RUNNER=pueue|serial, PUEUE_WINDOW (default 5) for the chain.
#   Pascal: BIN=work/newbuild16/bin OUT=work/transfer_golden
# Part chain: the prel library rebuilt from scratch as the distribution does
# (scripts/POSIX/miz2prel with makeenv for accom): a scratch MIZFILES whose
# prel/ starts with only what transfer does not make (hidden.dco/.dno, which
# the exporter cannot export, all .dre and tarski.axm, copied from
# work/mizfiles/prel); then for hidden, tarski_0, tarski, tarski_a and the
# rest of mml.lar, in dependency order: makeenv, exporter -q, transfer -p,
# moving the produced files into prel/ (tests/transfer/chain_one.sh).
# Writes OUT/chain/<article>.txt, OUT/chain_prel.sums (every file of the
# rebuilt prel) and OUT/chain_compare.txt (against work/mizfiles/prel).
# Part edge: OUT/edge/<case>.txt (tests/transfer/edge_cases.sh).
# Compare two runs: diff -r OUT1 OUT2 (no timings or paths in the files).
# REPO: the repository root (default: two levels above this script).
set -u
REPO=${REPO:-$(cd -P "$(dirname "$0")/../.." && pwd)}
cd "$REPO"
R=$PWD
BIN=$(cd "$BIN" && pwd)
EBIN=$(cd "${EBIN:-$BIN}" && pwd)
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
export LC_ALL=C BIN EBIN
PART=${PART:-all}
GOLD=$(readlink -f "$R/work/mizfiles/prel")
MML=$(readlink -f "$R/work/mizfiles/mml")
# Fixed name: a console message holding a path is padded to its length.
SCR=$R/work/transfer_scratch
T0=$(date +%s)

if [ "$PART" = all ] || [ "$PART" = chain ]; then
  MF=$SCR/mf
  rm -rf "$SCR" "$OUT/chain"; mkdir -p "$MF/prel" "$SCR/w" "$OUT/chain"
  for f in "$R"/work/mizfiles/*; do
    [ "$(basename "$f")" = prel ] || ln -s "$(readlink -f "$f")" "$MF/$(basename "$f")"
  done
  (cd "$GOLD" && find . -type f \( -name '*.dre' -o -name '*.axm' -o -name 'hidden.*' \) \
     -printf '%P\n') | sort > "$SCR/seeded"
  while read -r f; do mkdir -p "$MF/prel/$(dirname "$f")"; cp "$GOLD/$f" "$MF/prel/$f"; done < "$SCR/seeded"
  { echo hidden; echo tarski_0; echo tarski; echo tarski_a
    grep -vx tarski "$R/work/mizfiles/mml.lar"; } > "$SCR/list"
  [ -n "${LIMIT:-}" ] && { head -n "$LIMIT" "$SCR/list" > "$SCR/l2"; mv "$SCR/l2" "$SCR/list"; }
  python3 tests/transfer/environ_deps.py "$SCR/list" "$MML" > "$SCR/deps"
  echo "== chain $(wc -l < "$SCR/list") articles $(date +%T)"
  MIZFILES=$MF tests/transfer/run_dag.py transfer-chain "$SCR/deps" \
    "$R/tests/transfer/chain_one.sh" "$MML" "$SCR/w" "$OUT/chain"
  (cd "$MF/prel" && find . -type f -printf '%P\n' | sort | while read -r f; do
     echo "$f $(sha256sum < "$f" | cut -d' ' -f1)"; done) > "$OUT/chain_prel.sums"
  # Against the distributed prel: the files of the articles of the chain,
  # without the seeded ones.
  {
    sed 's/$/./' "$SCR/list" > "$SCR/prefixes"
    (cd "$GOLD" && find . -type f -printf '%P\n') | sort |
      awk -F/ 'NR==FNR { p[$0]; next } { n=$2; sub(/\..*/, ".", n); if (n in p) print }' \
        "$SCR/prefixes" - | grep -vxF -f "$SCR/seeded" > "$SCR/gold_files"
    (cd "$MF/prel" && find . -type f -printf '%P\n') | sort | grep -vxF -f "$SCR/seeded" > "$SCR/new_files"
    echo "golden files (articles of the chain, not seeded): $(wc -l < "$SCR/gold_files")"
    echo "rebuilt files (not seeded): $(wc -l < "$SCR/new_files")"
    echo "seeded: $(wc -l < "$SCR/seeded")"
    same=0
    while read -r f; do
      if [ ! -f "$MF/prel/$f" ]; then echo "MISSING $f"
      elif cmp -s "$GOLD/$f" "$MF/prel/$f"; then same=$((same + 1))
      else echo "DIFFERS $f"; fi
    done < "$SCR/gold_files"
    comm -13 "$SCR/gold_files" "$SCR/new_files" | sed 's/^/EXTRA /'
    echo "identical: $same"
  } > "$OUT/chain_compare.txt"
  rm -rf "$SCR"
  echo "== chain done $(( $(date +%s) - T0 ))s: $(grep -c '^identical\|^MISSING\|^DIFFERS\|^EXTRA' "$OUT/chain_compare.txt") lines"
fi

if [ "$PART" = all ] || [ "$PART" = edge ]; then
  echo "== edge $(date +%T)"
  rm -rf "$OUT/edge"
  MIZFILES=$R/work/mizfiles tests/transfer/edge_cases.sh "$MML" "$SCR/edge" "$OUT/edge"
  rm -rf "$SCR"
fi
echo "FINISHED $(( $(date +%s) - T0 ))s"

#!/bin/bash
# Rust chktest (work/chktest_rs/chktest, a copy of rust/target/release/chktest)
# on a list of articles (default: tests/harness/chk_sample_checker.txt), compared with
# chk_golden: compare_chk.py (records, .err, exit codes) and byte equality
# (cmp) of every .chk and .err.  Usage: verify_chk_sample_rs.sh OUTDIR [LIST]
# REPO: the repository root (default: the one this script is in). The sums of
# some goldens contain the MIZFILES path, so compare runs made with the same one.
set -u
REPO=${REPO:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$REPO/work"
export LC_ALL=C MIZFILES=$PWD/mizfiles RUNNER=pueue PUEUE_WINDOW=8 BIN=$PWD/${BUILD:-newbuild8}/bin
O=$1
S=${2:-$REPO/tests/harness/chk_sample_checker.txt}
rm -rf $O ${O}_base
echo "rust chktest start $(date +%T)"
ARTICLES=$PWD/$S CHKTEST=$PWD/chktest_rs/chktest REFRUN=$PWD/chk_golden \
  ../tests/mml/run_chktest.sh $O > $O.log 2>&1; echo "chktest rc=$? $(date +%T)"
mkdir -p ${O}_base/keep
while read -r a; do cp chk_golden/keep/$a.chk chk_golden/keep/$a.err ${O}_base/keep/ 2>/dev/null; /usr/bin/grep -P "^$a\t" chk_golden/results.tsv; done < $O/articles.txt | sort > ${O}_base/results.tsv
python3 ../tests/mml/compare_chk.py ${O}_base $O > $O.cmp 2>&1; echo "chktest compare rc=$?"
head -8 $O.cmp
n=0; bad=0
while read -r a; do
  for e in chk err; do
    n=$((n+1))
    if [ -f chk_golden/keep/$a.$e ] || [ -f $O/keep/$a.$e ]; then
      cmp -s chk_golden/keep/$a.$e $O/keep/$a.$e || { bad=$((bad+1)); echo "BYTES DIFFER $a.$e"; }
    fi
  done
done < $O/articles.txt
echo "byte comparison: $n files checked, $bad differ"
awk -F'\t' '{s+=$5} END {printf "sum of article times %.1f s\n", s}' $O/results.tsv
rm -rf ${O}_base
echo FINISHED

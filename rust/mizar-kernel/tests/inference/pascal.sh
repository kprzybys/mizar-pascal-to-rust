#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Gives the cases of cases.txt to a Mizar verifier and compares its verdicts
# with the expectations. Run it after changing cases.txt.
#
#   rust/mizar-kernel/tests/inference/pascal.sh <directory of makeenv and verifier>
#
# To record an expectation, use the original Pascal binaries; MIZFILES must be set.
set -euo pipefail
bin=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$here/../.." && INFERENCE_MIZ="$work/infer.miz" cargo test -q --test inference -- --ignored write_article >/dev/null)
cd "$work"
"$bin/makeenv" infer >makeenv.log 2>&1 || { cat makeenv.log infer.err 2>/dev/null; exit 1; }
"$bin/verifier" -qx infer >verifier.log 2>&1 || true
[ -f infer.err ] || { echo "no infer.err"; cat verifier.log; exit 1; }
awk '
  FILENAME == "infer.err" { if ($3 == 4) err[$1] = 1; else { print "other error: line " $1 " error " $3; bad++ } next }
  FILENAME == "infer.miz" {
    if (FNR in err) rejected = 1
    if ($1 == "::" && $2 == "case") { verdict[$3] = rejected ? "rejected" : "accepted"; rejected = 0 }
    next
  }
  /^(ok|fail|gap) / {
    n++
    # `# pascal accepts`: the known ellipsis error (PASCAL-ERROR 5)
    want = ($1 == "ok" || index($0, "# pascal accepts") > 0) ? "accepted" : "rejected"
    if (verdict[$2] != want) { print $2 ": " $1 ", but " verdict[$2]; bad++ }
  }
  END { printf "%d cases, %d differences\n", n, bad; exit (bad > 0 || n == 0) }
' infer.err infer.miz "$here/cases.txt"

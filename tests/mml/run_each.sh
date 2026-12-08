#!/bin/bash
# Runs `COMMAND... ARTICLE` for every article of LISTFILE, one task per
# article, started in the listed order.
# Usage: run_each.sh LABEL LISTFILE COMMAND [ARG...]
# RUNNER selects how:
#   xargs (default)  JOBS parallel processes (default: free cores,
#                    nproc - load average - 1)
#   pueue            one task per article in the shared pueue queue, labelled
#                    LABEL; at most PUEUE_WINDOW (default 6) of them queued
#                    or running at a time; finished ones are removed
#                    (PUEUE_GROUP: the pueue group, default: pueue's default;
#                    NICE: run each task under nice -n NICE)
#   pueuechunks      CHUNKS (default 11) pueue tasks in PUEUE_GROUP, each
#                    running its part of the list sequentially
# Exit status 1 if any task failed (the command itself, not the article).
set -eu

LABEL=$1
LIST=$2
shift 2

case "${RUNNER:-xargs}" in
  xargs)
    if [ -z "${JOBS:-}" ]; then
      LOAD=$(cut -d' ' -f1 /proc/loadavg | cut -d. -f1)
      JOBS=$(( $(nproc) - LOAD - 1 ))
      [ "$JOBS" -lt 1 ] && JOBS=1
    fi
    echo "run_each: $LABEL, $(wc -l < "$LIST") tasks, xargs -P $JOBS" >&2
    xargs -P "$JOBS" -I{} "$@" {} < "$LIST" || exit 1
    ;;
  pueue)
    # At most PUEUE_WINDOW (default 6) of these tasks are queued or running
    # at a time, so that the shared queue stays open to other users; finished
    # tasks are checked and removed from the queue as they complete.
    WINDOW=${PUEUE_WINDOW:-6}
    failed=$(mktemp)
    trap 'rm -f "$failed"' EXIT
    ids=()
    total=0
    # Checks the tracked tasks: records failed ones, removes finished ones
    # from the queue and from ids. A task no longer in the queue (another
    # user removed it) counts as failed, since its result is unknown.
    reap() {
      [ "${#ids[@]}" -eq 0 ] && return 0
      local done
      done=$(pueue status --json < /dev/null | python3 -c '
import json, sys
tasks = json.load(sys.stdin)["tasks"]
for k in sys.argv[1:]:
    if k not in tasks:  # removed by someone else: result unknown
        print(k, "FAILED", "(task removed from the queue)")
        continue
    st = tasks[k]["status"]
    if "Done" in st:
        ok = st["Done"].get("result") == "Success"
        print(k, "ok" if ok else "FAILED", "" if ok else tasks[k]["command"])
' "${ids[@]}")
      [ -z "$done" ] && return 0
      echo "$done" | awk '$2 == "FAILED"' >> "$failed"
      local finished
      finished=$(echo "$done" | awk '{ print $1 }')
      # shellcheck disable=SC2086
      pueue remove $finished < /dev/null > /dev/null
      local keep=() i
      for i in "${ids[@]}"; do
        echo "$finished" | grep -qx "$i" || keep+=("$i")
      done
      ids=("${keep[@]+"${keep[@]}"}")
    }
    while read -r a; do
      while [ "${#ids[@]}" -ge "$WINDOW" ]; do
        reap
        [ "${#ids[@]}" -ge "$WINDOW" ] && sleep 2
      done
      # pueue runs the task through a shell: quote every word
      ids+=("$(pueue add -p ${PUEUE_GROUP:+-g "$PUEUE_GROUP"} -l "$LABEL" -- "$(printf '%q ' ${NICE:+nice -n "$NICE"} "$@" "$a")" < /dev/null)")
      total=$((total + 1))
    done < "$LIST"
    while [ "${#ids[@]}" -gt 0 ]; do
      reap
      [ "${#ids[@]}" -gt 0 ] && sleep 2
    done
    echo "run_each: $LABEL, $total tasks done in pueue (window $WINDOW)" >&2
    if [ -s "$failed" ]; then
      echo "run_each: failed tasks:" >&2
      cat "$failed" >&2
      exit 1
    fi
    ;;
  pueuechunks)
    # CHUNKS (default 11) pueue tasks, each running its share of the list
    # one article after another; for long lists when `pueue status --json`
    # is slow (many finished tasks of other groups in the queue)
    CHUNKS=${CHUNKS:-11}
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    awk -v n="$CHUNKS" -v d="$tmp" '{ print > (d "/c" (NR - 1) % n) }' "$LIST"
    ids=()
    for c in "$tmp"/c*; do
      ids+=("$(pueue add -p ${PUEUE_GROUP:+-g "$PUEUE_GROUP"} -l "$LABEL" -- \
        "$(printf '%q ' bash -c 'f=$1; shift; while read -r a; do ${NICE:+nice -n $NICE} "$@" "$a" || exit 1; done < "$f"' _ "$c" "$@")" < /dev/null)")
    done
    # shellcheck disable=SC2068
    pueue wait ${ids[@]} > /dev/null < /dev/null
    bad=0
    for i in "${ids[@]}"; do
      pueue status --json < /dev/null | python3 -c '
import json, sys
st = json.load(sys.stdin)["tasks"][sys.argv[1]]["status"]
sys.exit(0 if "Done" in st and st["Done"].get("result") == "Success" else 1)' "$i" || { echo "run_each: task $i failed" >&2; bad=1; }
    done
    # shellcheck disable=SC2068
    pueue remove ${ids[@]} < /dev/null > /dev/null
    echo "run_each: $LABEL, $(wc -l < "$LIST") tasks in $CHUNKS pueue chunks" >&2
    exit $bad
    ;;
  *)
    echo "run_each: unknown RUNNER ${RUNNER}" >&2
    exit 2
    ;;
esac

#!/usr/bin/env python3
"""Chooses the verifier-time limit N of the reduced review list (step R1.0).

Usage: choose_n.py TIMES.tsv VERIFIER_RESULTS.tsv MML.LAR BUDGET_CPU_S OUT_TIMING OUT_LIST
TIMES.tsv: runner.py times (tool name step wall user sys maxrss) of the -q
sample runs (names "<art>.q"). For each sample article the CPU time (user+sys)
of the five tools is summed; the cost of an MML article is estimated as its
Pascal verifier time (results.tsv column 5) times the mean ratio
cost/verifier-time of the sample articles in the same verifier-time bin
(bins: deciles of the sample). N is the largest verifier time such that the
estimated cost of all MML articles below it is <= BUDGET. Writes
OUT_TIMING (art, verifier s, per-tool CPU s, total, ratio) and OUT_LIST
(articles of mml.lar with verifier time < N, in mml.lar order); prints N,
the list size and the estimate.
"""
import bisect
import sys

TOOLS = ["relprem", "chkrprem", "relinfer", "reliters", "trivdemo"]


def main():
    times, res, lar, budget, out_t, out_l = sys.argv[1:7]
    budget = float(budget)
    vt = {}
    for l in open(res):
        f = l.rstrip("\n").split("\t")
        try:
            vt[f[0]] = float(f[4])
        except (IndexError, ValueError):
            pass
    cost = {}
    for l in open(times):
        f = l.rstrip("\n").split("\t")
        if not f[1].endswith(".q") or f[0] not in TOOLS:
            continue
        a = f[1][:-2]
        cost.setdefault(a, {})[f[0]] = float(f[4]) + float(f[5])
    sample = sorted((vt[a], a) for a, c in cost.items() if len(c) == 5 and a in vt)
    with open(out_t, "w") as fh:
        fh.write("art\tverifier_s\t" + "\t".join(TOOLS) + "\ttotal_cpu_s\tratio\n")
        for v, a in sample:
            tot = sum(cost[a].values())
            fh.write("%s\t%.2f\t%s\t%.2f\t%.1f\n" % (a, v, "\t".join("%.2f" % cost[a][t] for t in TOOLS),
                                                   tot, tot / max(v, 0.01)))
    # decile bins of the sample by verifier time
    k = 10
    edges = [sample[len(sample) * i // k][0] for i in range(1, k)]
    ratio = []
    for b in range(k):
        rs = [sum(cost[a].values()) / max(v, 0.01) for v, a in sample
              if bisect.bisect_right(edges, v) == b]
        ratio.append(sum(rs) / len(rs) if rs else 0)
    arts = [l.strip() for l in open(lar) if l.strip()]
    mml = sorted((vt[a], a) for a in arts if a in vt)
    acc, n_lim, chosen = 0.0, 0.0, 0
    for v, a in mml:
        c = v * ratio[bisect.bisect_right(edges, v)]
        if acc + c > budget:
            n_lim = v
            break
        acc += c
        chosen += 1
    else:
        n_lim = float("inf")
    keep = {a for v, a in mml[:chosen]}
    with open(out_l, "w") as fh:
        fh.write("# review full list: mml.lar articles with Pascal verifier time < %.2f s "
                 "(estimated 5-tool CPU %.0f s); tests/review/choose_n.py\n" % (n_lim, acc))
        for a in arts:
            if a in keep:
                fh.write(a + "\n")
    print("N=%.2f s: %d of %d articles, estimated %.0f CPU s (%.2f h); bin ratios %s; sample total %.0f CPU s"
          % (n_lim, chosen, len(mml), acc, acc / 3600, " ".join("%.1f" % r for r in ratio),
             sum(sum(c.values()) for c in cost.values())))


if __name__ == "__main__":
    main()

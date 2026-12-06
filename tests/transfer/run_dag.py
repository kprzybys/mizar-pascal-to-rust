#!/usr/bin/env python3
"""Runs `COMMAND... article` for every line "article dep..." of DEPSFILE,
an article only after all its deps have finished (whatever their result).
RUNNER=pueue (default): one task per article in the shared pueue queue,
labelled LABEL, at most PUEUE_WINDOW (default 5) queued or running at a
time; finished tasks are removed.  RUNNER=serial: one after another, in
file order.  Exit status 1 if any command failed.
Usage: run_dag.py LABEL DEPSFILE COMMAND [ARG...]"""
import json
import os
import shlex
import subprocess
import sys
import time

label, depsfile, cmd = sys.argv[1], sys.argv[2], sys.argv[3:]
order, deps = [], {}
for line in open(depsfile):
    w = line.split()
    if w:
        order.append(w[0])
        deps[w[0]] = set(w[1:])
failed = []

if os.environ.get("RUNNER", "pueue") == "serial":
    for a in order:
        if subprocess.call(cmd + [a], stdin=subprocess.DEVNULL) != 0:
            failed.append(a)
else:
    window = int(os.environ.get("PUEUE_WINDOW", "5"))
    done, running = set(), {}  # running: task id -> article
    pending = list(order)
    t0 = time.time()
    while pending or running:
        ready = [a for a in pending if deps[a] <= done]
        for a in ready[: max(0, window - len(running))]:
            out = subprocess.check_output(
                ["pueue", "add", "-p", "-l", label, "--",
                 " ".join(shlex.quote(x) for x in cmd + [a])],
                stdin=subprocess.DEVNULL, text=True).strip()
            running[out] = a
            pending.remove(a)
        time.sleep(1)
        tasks = json.loads(subprocess.check_output(
            ["pueue", "status", "--json"], stdin=subprocess.DEVNULL))["tasks"]
        fin = []
        for k, a in list(running.items()):
            if k not in tasks:
                failed.append(a + " (task removed from the queue)")
            else:
                st = tasks[k]["status"]
                if not (isinstance(st, dict) and "Done" in st):
                    continue
                if st["Done"].get("result") != "Success":
                    failed.append(a)
            fin.append(k)
            done.add(a)
            del running[k]
        if fin:
            subprocess.call(["pueue", "remove"] + fin, stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL)
        if fin and len(done) % 100 < len(fin):
            print(f"run_dag: {label} {len(done)}/{len(order)} "
                  f"{int(time.time() - t0)}s", file=sys.stderr, flush=True)
print(f"run_dag: {label}, {len(order)} articles done", file=sys.stderr)
if failed:
    print("run_dag: failed:", *failed, file=sys.stderr)
    sys.exit(1)

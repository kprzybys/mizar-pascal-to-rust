#!/usr/bin/env python3
"""Runs review-tool cases (JSONL of tests/review/gen_cases.py) and records what
they do (step R1.0 of docs/PORTING_HISTORY.md; interface: tests/review/INTERFACE.md).

Usage: runner.py CASES.jsonl OUT BIN [--shard I/N | --cases I,J,..] [--keep-all]
Environment: MIZFILES (passed to the tools), REPO (repository root),
  REV_INPUTS (default REPO/work/rev_inputs: mutants with their environment),
  CHK_INPUTS (default REPO/work/chk_inputs: MML articles with their environment),
  PT_INPUTS (default REPO/work/pt_inputs: tests/parsertools/prepare_inputs.sh),
  PARSE_INPUTS (default REPO/work/parse_inputs: tests/parser/run_mml.sh prepare
  and mutate; MML articles and mut_* mutants, tests/wsm),
  ENV_INPUTS (default REPO/work/env_inputs: tests/envtools/prepare_inputs.sh;
  src "env" is its art/, "voc" its voc/),
  TIMEOUT (seconds per run, default 1800; the run is then killed with SIGKILL
  and its RC recorded as "timeout").

A case is {"set", "tool", "name", "art", "src": "rev"|"chk"|"pt"|"parse"|"env"|"voc"|"r6",
"steps": [...], "extra": optional, more files of the src directory to copy,
"arthash": optional, true: files.txt ends with the sha256 of <art>.miz after
the last step (parser tools, tests/parsertools); "keep": optional, the
extensions of the created/changed files copied to files/ (default .err .edt
.ali)};
the files <art>.* of the src directory are copied into a fresh directory
WORK/<tool>/<name>, then the steps run there: {"argv": [...]} (argv[0] is the
tool name, run from BIN; "$CASE" and "$MIZFILES" are expanded), {"sh": cmd}
(setup by /bin/sh), {"write": {file: content}} (setup: writes the files;
content is a string, encoded as UTF-8, or {"b64": ...} for raw bytes),
{"unset": [vars]}, {"setenv": {var: value}}.
src "r6" is R6_INPUTS (default REPO/work/r6_inputs, tests/r6tools/prepare_inputs.sh).
Recorded under OUT/<tool>/<name>/:
  log        per step: argv (unexpanded), stdout, stderr (raw bytes, the BIN,
             MIZFILES, case and repository paths replaced by $BIN, $MIZFILES,
             $CASE, $REPO), exit code
  files.txt  per step the created (+), changed (~) and deleted (-) files with
             sha256 and size (of the content with the same path replacement);
             the copied inputs themselves are not listed
  files/<step>/<path>  copies of created/changed .err, .edt, .ali files (all
             created/changed files with --keep-all)
A summary line per case "set tool name rcs errlines edtlines codes" goes to
OUT/summary.<shard>.tsv (errlines/edtlines: lines of <art>.err/.edt after the
last step, "-" if absent; codes: the distinct error codes of the .err), and
"tool name wall user sys maxrss_kb" per step to OUT/times.<shard>.tsv (not
compared).
"""
import base64
import hashlib
import json
import os
import resource
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time

KEEP_EXT = (".err", ".edt", ".ali")


def snapshot(d, norm):
    res = {}
    for root, dirs, files in os.walk(d):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(root, f)
            rel = os.path.relpath(p, d)
            try:
                with open(p, "rb") as fh:
                    b = norm(fh.read())
                res[rel] = (hashlib.sha256(b).hexdigest(), len(b))
            except OSError:
                st = os.lstat(p)
                res[rel] = ("unreadable-mode-%o" % stat.S_IMODE(st.st_mode), st.st_size)
    return res


def unlock(d):
    os.chmod(d, 0o755)
    for root, dirs, files in os.walk(d):
        for x in dirs:
            os.chmod(os.path.join(root, x), 0o755)


def run(exp, cwd, env, timeout):
    """Runs exp; returns rc (int or "timeout"), stdout, stderr, rusage, wall."""
    with tempfile.TemporaryFile() as fo, tempfile.TemporaryFile() as fe:
        t0 = time.monotonic()
        p = subprocess.Popen(exp, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=fo, stderr=fe,
                             start_new_session=True)
        rc, ru = None, None
        while True:
            pid, status, ru = os.wait4(p.pid, os.WNOHANG)
            if pid:
                rc = os.waitstatus_to_exitcode(status)
                if rc < 0:
                    rc = "signal%d" % -rc
                break
            if time.monotonic() - t0 > timeout:
                os.killpg(p.pid, signal.SIGKILL)
                pid, status, ru = os.wait4(p.pid, 0)
                rc = "timeout"
                break
            time.sleep(0.01)
        p.returncode = 0
        wall = time.monotonic() - t0
        fo.seek(0)
        fe.seek(0)
        return rc, fo.read(), fe.read(), ru, wall


def main():
    args = sys.argv[1:]
    shard, only, keepall = (0, 1), None, False
    pos = []
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--shard":
            s, n = args[i + 1].split("/")
            shard = (int(s), int(n))
            i += 2
        elif a == "--cases":
            only = [int(x) for x in args[i + 1].split(",")]
            i += 2
        elif a == "--keep-all":
            keepall = True
            i += 1
        else:
            pos.append(a)
            i += 1
    cases_file, out, bindir = pos
    out = os.path.abspath(out)
    bindir = os.path.abspath(bindir)
    repo = os.environ.get("REPO", os.getcwd())
    srcs = {"rev": os.environ.get("REV_INPUTS", os.path.join(repo, "work/rev_inputs")),
            "chk": os.environ.get("CHK_INPUTS", os.path.join(repo, "work/chk_inputs")),
            "pt": os.environ.get("PT_INPUTS", os.path.join(repo, "work/pt_inputs")),
            "parse": os.environ.get("PARSE_INPUTS", os.path.join(repo, "work/parse_inputs")),
            "env": os.environ.get("ENV_INPUTS", os.path.join(repo, "work/env_inputs")) + "/art",
            "voc": os.environ.get("ENV_INPUTS", os.path.join(repo, "work/env_inputs")) + "/voc",
            "r6": os.environ.get("R6_INPUTS", os.path.join(repo, "work/r6_inputs"))}
    mizfiles = os.environ.get("MIZFILES", "")
    timeout = float(os.environ.get("TIMEOUT", "1800"))
    tag = "c%d" % only[0] if only else "%d" % shard[0]
    work = os.path.join(out, ".work.%s" % tag)
    if os.path.exists(work):
        unlock(work)
        shutil.rmtree(work)
    os.makedirs(work)
    reps = []
    for p, t in ((bindir, "$BIN"), (os.path.realpath(bindir), "$BIN"),
                 (mizfiles.rstrip("/"), "$MIZFILES"),
                 (os.path.realpath(mizfiles) if mizfiles else "", "$MIZFILES"),
                 (repo, "$REPO"), (os.path.realpath(repo), "$REPO")):
        if p and len(p) > 1:
            reps.append((p.encode(), t.encode()))
    # longest first, so that a path inside another one is replaced whole
    reps.sort(key=lambda x: -len(x[0]))
    with open(cases_file) as f:
        cases = [json.loads(l) for l in f if l.strip()]
    summary, times = [], []
    for idx, c in enumerate(cases):
        if only is not None:
            if idx not in only:
                continue
        elif idx % shard[1] != shard[0]:
            continue
        tool, name, art = c["tool"], c["name"], c["art"]
        d = os.path.join(work, tool, name)
        os.makedirs(d)
        src = srcs[c["src"]]
        for f in sorted(os.listdir(src)):
            if f.startswith(art + ".") and "." not in f[len(art) + 1:]:
                shutil.copyfile(os.path.join(src, f), os.path.join(d, f))
        for f in c.get("extra", []):
            shutil.copyfile(os.path.join(src, f), os.path.join(d, f))
        caserep = [(d.encode(), b"$CASE"), (os.path.realpath(d).encode(), b"$CASE")]

        def norm(b):
            for p, t in caserep + reps:
                b = b.replace(p, t)
            return b

        o = os.path.join(out, tool, name)
        if os.path.exists(o):
            shutil.rmtree(o)
        os.makedirs(o)
        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
        if mizfiles:
            env["MIZFILES"] = mizfiles
        log, listing, rcs = [], [], []
        prev = snapshot(d, norm)
        listing.append("inputs %d files" % len(prev))
        stepno = 0
        for st in c["steps"]:
            if "sh" in st or "write" in st:
                if "sh" in st:
                    r = subprocess.run(["/bin/sh", "-c", st["sh"]], cwd=d, env=env,
                                       stdin=subprocess.DEVNULL, capture_output=True)
                    log.append(b"== setup: %s rc %d\n" % (st["sh"].encode(), r.returncode))
                else:
                    for p, content in sorted(st["write"].items()):
                        full = os.path.join(d, p)
                        os.makedirs(os.path.dirname(full) or d, exist_ok=True)
                        data = base64.b64decode(content["b64"]) if isinstance(content, dict) \
                            else content.encode("utf-8")
                        with open(full, "wb") as fh:
                            fh.write(data)
                    log.append(b"== setup: write %s\n" % ", ".join(sorted(st["write"])).encode())
                now = snapshot(d, norm)
                for p in sorted(set(prev) | set(now)):
                    if p not in now:
                        listing.append("setup - %s" % p)
                    elif p not in prev or now[p] != prev[p]:
                        listing.append("setup + %s %s %d" % (p, now[p][0], now[p][1]))
                prev = now
                continue
            if "unset" in st:
                for v in st["unset"]:
                    env.pop(v, None)
                continue
            if "setenv" in st:
                for k, v in st["setenv"].items():
                    env[k] = v.replace("$CASE", d)
                continue
            stepno += 1
            argv = st["argv"]
            exp = [os.path.join(bindir, argv[0])] + [
                a.replace("$MIZFILES", env.get("MIZFILES", "")).replace("$CASE", d) for a in argv[1:]]
            rc, so, se, ru, wall = run(exp, d, env, timeout)
            times.append("%s\t%s\t%d\t%.2f\t%.2f\t%.2f\t%d\n" % (tool, name, stepno, wall, ru.ru_utime,
                                                               ru.ru_stime, ru.ru_maxrss))
            rcs.append(str(rc))
            log.append(b"== step %d: %s\n" % (stepno, json.dumps(argv).encode()))
            for t, b in ((b"stdout", so), (b"stderr", se)):
                b = norm(b)
                log.append(b"-- %s (%d bytes)\n" % (t, len(b)))
                if b:
                    log.append(b)
                    if not b.endswith(b"\n"):
                        log.append(b"\n\\ no newline at end\n")
            log.append(b"-- rc %s\n" % str(rc).encode())
            now = snapshot(d, norm)
            listing.append("step %d" % stepno)
            for p in sorted(set(prev) | set(now)):
                if p not in now:
                    listing.append("- %s" % p)
                elif p not in prev:
                    listing.append("+ %s %s %d" % (p, now[p][0], now[p][1]))
                elif now[p] != prev[p]:
                    listing.append("~ %s %s %d" % (p, now[p][0], now[p][1]))
                else:
                    continue
                if p in now and (keepall or p.endswith(tuple(c.get("keep", KEEP_EXT)))) and not now[p][0].startswith("unreadable"):
                    dst = os.path.join(o, "files", str(stepno), p)
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    with open(os.path.join(d, p), "rb") as fi, open(dst, "wb") as fo:
                        fo.write(norm(fi.read()))
            prev = now
        with open(os.path.join(o, "log"), "wb") as fh:
            fh.write(b"".join(log))
        if c.get("arthash"):
            p = os.path.join(d, art + ".miz")
            if os.path.isfile(p):
                with open(p, "rb") as fh:
                    listing.append("article %s" % hashlib.sha256(fh.read()).hexdigest())
            else:
                listing.append("article -")
        with open(os.path.join(o, "files.txt"), "w") as fh:
            fh.write("\n".join(listing) + "\n")
        stats = []
        codes = set()
        for ext in (".err", ".edt"):
            p = os.path.join(d, art + ext)
            if os.path.isfile(p):
                with open(p, "rb") as fh:
                    ls = fh.read().splitlines()
                stats.append(str(len(ls)))
                if ext == ".err":
                    for l in ls:
                        w = l.split()
                        if len(w) >= 3:
                            codes.add(int(w[2]) if w[2].isdigit() else w[2].decode("latin-1"))
            else:
                stats.append("-")
        summary.append("%s\t%s\t%s\t%s\t%s\t%s\t%s\n" % (
            c["set"], tool, name, ",".join(rcs), stats[0], stats[1],
            ",".join(str(x) for x in sorted(codes, key=str))))
        unlock(d)
        shutil.rmtree(d)
    with open(os.path.join(out, "summary.%s.tsv" % tag), "w") as fh:
        fh.writelines(summary)
    with open(os.path.join(out, "times.%s.tsv" % tag), "w") as fh:
        fh.writelines(times)
    shutil.rmtree(work)


if __name__ == "__main__":
    main()

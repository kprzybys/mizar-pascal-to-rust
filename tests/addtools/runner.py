#!/usr/bin/env python3
"""Runs addtools cases (JSONL of gen_cases.py) and records what they do.

Usage: runner.py CASES.jsonl OUT BIN [--shard I/N] [--keep-files] [--work DIR]
Environment: MIZFILES (passed to the tools), REPO (root for "src" files).

Each case runs in its own fresh directory DIR/<tool>/<name>. Recorded under
OUT/<tool>/<name>/:
  log        per step: argv (unexpanded), stdout, stderr (raw bytes with the
             BIN, MIZFILES, case and repository paths replaced by $BIN,
             $MIZFILES, $CASE, $REPO), exit code
  files.txt  "before" listing, then per step the created (+), changed (~) and
             deleted (-) files with sha256 and size, then the "final" listing
  files/<step>/<path>  (with --keep-files) copies of created/changed files
A summary line per case "tool name rcs effect" goes to OUT/summary.<I>.tsv.
The tools get a fixed environment: PATH=/usr/bin:/bin, LC_ALL=C, MIZFILES.
"""
import base64
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys

TIMEOUT = 60


def snapshot(d):
    res = {}
    for root, dirs, files in os.walk(d):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(root, f)
            rel = os.path.relpath(p, d)
            try:
                with open(p, "rb") as fh:
                    b = fh.read()
                res[rel] = (hashlib.sha256(b).hexdigest(), len(b))
            except OSError:
                st = os.lstat(p)
                res[rel] = ("unreadable-mode-%o" % stat.S_IMODE(st.st_mode), st.st_size)
    return res


def fix_perms(d):
    for root, dirs, files in os.walk(d):
        for x in dirs + files:
            p = os.path.join(root, x)
            if not os.path.islink(p):
                os.chmod(p, 0o755 if os.path.isdir(p) else 0o644)
    os.chmod(d, 0o755)


def unlock(d):
    """Make the case tree readable/writable again (setup may have locked it)."""
    os.chmod(d, 0o755)
    for root, dirs, files in os.walk(d):
        for x in dirs:
            os.chmod(os.path.join(root, x), 0o755)


def main():
    args = sys.argv[1:]
    shard, keep, work = (0, 1), False, None
    pos = []
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--shard":
            s, n = args[i + 1].split("/")
            shard = (int(s), int(n))
            i += 2
        elif a == "--keep-files":
            keep = True
            i += 1
        elif a == "--work":
            work = args[i + 1]
            i += 2
        else:
            pos.append(a)
            i += 1
    cases_file, out, bindir = pos
    out = os.path.abspath(out)
    bindir = os.path.abspath(bindir)
    repo = os.environ.get("REPO", os.getcwd())
    mizfiles = os.environ.get("MIZFILES", "")
    work = os.path.abspath(work or os.path.join(out, ".work.%d" % shard[0]))
    if os.path.exists(work):
        unlock(work)
        shutil.rmtree(work)
    os.makedirs(work)
    reps = []
    for p, tag in ((bindir, "$BIN"), (os.path.realpath(bindir), "$BIN"),
                   (mizfiles.rstrip("/"), "$MIZFILES"), (os.path.realpath(mizfiles) if mizfiles else "", "$MIZFILES"),
                   (repo, "$REPO"), (os.path.realpath(repo), "$REPO")):
        if p and len(p) > 1:
            reps.append((p.encode(), tag.encode()))
    with open(cases_file) as f:
        cases = [json.loads(l) for l in f if l.strip()]
    summary = []
    for idx, c in enumerate(cases):
        if idx % shard[1] != shard[0]:
            continue
        tool, name = c["tool"], c["name"]
        d = os.path.join(work, tool, name)
        os.makedirs(d)
        for path, spec in c["files"].items():
            p = os.path.join(d, path)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            if "src" in spec:
                shutil.copyfile(os.path.join(repo, spec["src"]), p)
            else:
                with open(p, "wb") as fh:
                    fh.write(base64.b64decode(spec["data"]))
        initial = snapshot(d)
        for path, mode in c.get("modes", {}).items():
            os.chmod(os.path.join(d, path), int(mode, 8))
        o = os.path.join(out, tool, name)
        if os.path.exists(o):
            shutil.rmtree(o)
        os.makedirs(o)
        caserep = [(d.encode(), b"$CASE"), (os.path.realpath(d).encode(), b"$CASE")]

        def norm(b):
            for p, t in caserep + reps:
                b = b.replace(p, t)
            return b

        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
        if mizfiles:
            env["MIZFILES"] = mizfiles
        log = []
        listing = ["before"] + ["  %s %s %d" % (p, h, s) for p, (h, s) in sorted(snapshot(d).items())]
        prev = snapshot(d)
        rcs = []
        touched = set()
        stepno = 0
        for st in c["steps"]:
            if "sh" in st:
                r = subprocess.run(["/bin/sh", "-c", st["sh"]], cwd=d, env=env,
                                   stdin=subprocess.DEVNULL, capture_output=True)
                if r.returncode:
                    log.append(b"== setup failed: %s rc %d\n" % (st["sh"].encode(), r.returncode))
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
            try:
                r = subprocess.run(exp, cwd=d, env=env, stdin=subprocess.DEVNULL,
                                   capture_output=True, timeout=TIMEOUT)
                rc, so, se = r.returncode, r.stdout, r.stderr
            except subprocess.TimeoutExpired as e:
                rc, so, se = "timeout", e.stdout or b"", e.stderr or b""
            rcs.append(str(rc))
            log.append(b"== step %d: %s\n" % (stepno, json.dumps(argv).encode()))
            for tag, b in ((b"stdout", so), (b"stderr", se)):
                b = norm(b)
                log.append(b"-- %s (%d bytes)\n" % (tag, len(b)))
                if b:
                    log.append(b)
                    if not b.endswith(b"\n"):
                        log.append(b"\n\\ no newline at end\n")
            log.append(b"-- rc %s\n" % str(rc).encode())
            now = snapshot(d)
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
                touched.add(p)
                if keep and p in now and not now[p][0].startswith("unreadable"):
                    dst = os.path.join(o, "files", str(stepno), p)
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    shutil.copyfile(os.path.join(d, p), dst)
            prev = now
        final = snapshot(d)
        listing.append("final")
        listing += ["  %s %s %d" % (p, h, s) for p, (h, s) in sorted(final.items())]
        with open(os.path.join(o, "log"), "wb") as fh:
            fh.write(b"".join(log))
        with open(os.path.join(o, "files.txt"), "w") as fh:
            fh.write("\n".join(listing) + "\n")
        eff = c["effect"]
        e = 0
        if eff.startswith("changed:"):
            f = eff[8:]
            e = int(f in final and final[f] != initial.get(f))
        elif eff.startswith("differs:"):
            a, b = eff[8:].split(":")
            e = int(a in final and (b not in initial or final[a] != initial[b]))
        elif eff.startswith("touched:"):
            e = int(eff[8:] in touched)
        elif eff == "rc1":
            e = int(bool(rcs) and rcs[-1] == "1")
        summary.append("%s\t%s\t%s\t%d\n" % (tool, name, ",".join(rcs), e))
        fix_perms(d)
        shutil.rmtree(d)
    with open(os.path.join(out, "summary.%d.tsv" % shard[0]), "w") as fh:
        fh.writelines(summary)
    shutil.rmtree(work)


if __name__ == "__main__":
    main()

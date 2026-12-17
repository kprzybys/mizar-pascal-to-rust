#!/usr/bin/env python3
"""Fuzz the Mizar programs with damaged input.

Python 3 standard library only.  Every case runs in its own directory under
/tmp with a time limit and a memory limit (RLIMIT_AS in the child).

Usage:
  fuzz.py [options] SEED CASES PROGRAMDIR KIND [SUBKIND]

  PROGRAMDIR  directory with the Rust programs (bin/)
  KIND        a  articles (small ones from tests/minimml, tests/pascal_errors
                 and $MIZFILES/mml), damaged in many ways
              b  the files made by makeenv, damaged before verifier runs
              c  vocabulary and .frm files

Options:
  --pascal DIR    the Pascal programs to compare with (kind a; default /pascal)
  --mizfiles DIR  the Mizar library (default $MIZFILES)
  --timeout S     seconds per program run (default 20)
  --memory MB     address-space limit per program run (default 1024)
  --keep DIR      where to keep the cases that are not "ok"
  --reduce        reduce every kept case before writing it down
  --subkind ...
  --list          print the classification of every case, one line each

The classifications:
  ok            no signal, no panic, and for kind a the same .err as Pascal
  signal-...    killed by a signal (SEGV, ABRT, ...)
  panic         the .err has 1216, or the program printed a Rust panic
  no-end        the time limit was hit
  too-much-memory  the memory limit was hit
  EMPTY-ERR-WORST  exit code 0 and an empty .err where Pascal reports errors
  err-differs   another .err than Pascal (kind a)

Seeded: the same seed and arguments make the same cases.  The fuzzer is
deterministic; the programs are expected to be deterministic too.
"""
import argparse
import os
import random
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))

TOKEN = re.compile(rb"\S+|\s+")
BRACKETS = b"()[]{}"


def sources(mizfiles):
    """The articles to damage: small ones first."""
    out = []
    for d in (os.path.join(ROOT, "tests", "minimml", "mml"),
              os.path.join(ROOT, "tests", "pascal_errors")):
        if os.path.isdir(d):
            for f in sorted(os.listdir(d)):
                if f.endswith(".miz"):
                    out.append(os.path.join(d, f))
    mml = os.path.join(mizfiles, "mml")
    if os.path.isdir(mml):
        names = sorted(f for f in os.listdir(mml) if f.endswith(".miz"))
        # small articles first, so that a case stays cheap
        names.sort(key=lambda f: os.path.getsize(os.path.join(mml, f)))
        out.extend(os.path.join(mml, f) for f in names[:40])
    return out or []


def tokens(data):
    return TOKEN.findall(data)


def other_token_pool(files, rnd, src):
    pool = []
    for f in rnd.sample(files, min(len(files), 3)):
        if f == src:
            continue
        try:
            with open(f, "rb") as fh:
                pool.extend(t for t in tokens(fh.read()) if not t.isspace())
        except OSError:
            pass
    return pool or [b"theorem"]


def damage_article(data, rnd, files, src):
    """One random damage to an article.  Returns the new bytes."""
    kind = rnd.choice(["delete", "double", "exchange", "foreign", "bracket",
                       "cut", "odd", "longline", "longname", "nest", "lines"])
    toks = tokens(data)
    idx = [i for i, t in enumerate(toks) if not t.isspace()]
    if not idx:
        return data
    i = rnd.choice(idx)
    if kind == "delete":
        n = rnd.randint(1, max(1, len(idx) // 10))
        for j in sorted(idx[idx.index(i):][:n], reverse=True):
            toks[j] = b""
    elif kind == "double":
        toks[i] = toks[i] * rnd.randint(2, 4)
    elif kind == "exchange":
        j = rnd.choice(idx)
        toks[i], toks[j] = toks[j], toks[i]
    elif kind == "foreign":
        toks[i] = rnd.choice(other_token_pool(files, rnd, src))
    elif kind == "bracket":
        b = bytes([rnd.choice(BRACKETS)])
        if rnd.random() < 0.5:
            toks[i] = toks[i] + b
        else:
            toks[i] = toks[i].replace(b, b"", 1)
    elif kind == "cut":
        p = rnd.randrange(1, max(2, len(data)))
        data = data[:p]
        return data
    elif kind == "odd":
        p = rnd.randrange(len(data) + 1)
        odd = bytes(rnd.randrange(256) for _ in range(rnd.randint(1, 8)))
        data = data[:p] + odd + data[p:]
        return data
    elif kind == "longline":
        p = rnd.randrange(len(data) + 1)
        n = rnd.choice([1000, 10000, 100000])
        data = data[:p] + b"x" * n + data[p:]
        return data
    elif kind == "longname":
        toks[i] = b"A" * rnd.choice([1000, 10000, 100000])
    elif kind == "nest":
        depth = rnd.choice([1000, 10000, 100000])
        toks[i] = toks[i] + b"(" * depth + b")" * depth
    elif kind == "lines":
        lines = data.split(b"\n")
        if len(lines) > 4:
            a = rnd.randrange(len(lines))
            b = rnd.randrange(a, len(lines))
            del lines[a:b]
            data = b"\n".join(lines)
            return data
    return b"".join(toks)


def damage_bytes(data, rnd, what="file"):
    """A damage that does not care about the file format."""
    kind = rnd.choice(["flip", "delete", "cut", "zero", "longline", "odd",
                       "truncate-line"])
    if kind == "flip" and data:
        p = rnd.randrange(len(data))
        data = data[:p] + bytes([data[p] ^ (1 << rnd.randrange(8))]) + data[p + 1:]
    elif kind == "delete" and data:
        p = rnd.randrange(len(data))
        n = rnd.randint(1, 64)
        data = data[:p] + data[p + n:]
    elif kind == "cut":
        data = data[: rnd.randrange(len(data) + 1)]
    elif kind == "zero":
        p = rnd.randrange(len(data) + 1)
        data = data[:p] + b"\0" * rnd.randint(1, 64) + data[p:]
    elif kind == "longline":
        p = rnd.randrange(len(data) + 1)
        data = data[:p] + b"x" * rnd.choice([1000, 100000]) + data[p:]
    elif kind == "odd":
        p = rnd.randrange(len(data) + 1)
        data = data[:p] + bytes(rnd.randrange(256) for _ in range(rnd.randint(1, 16))) + data[p:]
    elif kind == "truncate-line" and data:
        lines = data.split(b"\n")
        lines[rnd.randrange(len(lines))] = lines[rnd.randrange(len(lines))][: rnd.randrange(20)]
        data = b"\n".join(lines)
    return data


def mem_limit(mb):
    def setit():
        n = mb * 1024 * 1024
        resource.setrlimit(resource.RLIMIT_AS, (n, n))
    return setit


def run(cmd, cwd, timeout, mb, env=None):
    """Run one program.  Returns (rc, out, err, timed_out, mem_hit)."""
    try:
        p = subprocess.run(cmd, cwd=cwd, timeout=timeout, preexec_fn=mem_limit(mb),
                           env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        out, err, rc = p.stdout, p.stderr, p.returncode
        timed = False
    except subprocess.TimeoutExpired as e:
        out = e.stdout or b""
        err = e.stderr or b""
        rc = None
        timed = True
    mem = (b"memory allocation" in err or b"Cannot allocate memory" in err
           or b"out of memory" in err.lower())
    return rc, out, err, timed, mem


def read_err(d):
    """The .err files written in the case directory, joined."""
    err = b""
    for f in sorted(os.listdir(d)):
        if f.endswith(".err"):
            try:
                with open(os.path.join(d, f), "rb") as fh:
                    err += fh.read()
            except OSError:
                pass
    return err


def classify(rc, errfile, stderr, timed, mem, pas=None):
    if mem:
        return "too-much-memory"
    if timed:
        return "no-end"
    if rc is not None and rc < 0:
        try:
            name = signal.Signals(-rc).name
        except ValueError:
            name = str(-rc)
        return "signal-" + name
    if re.search(rb"(?m)^\d+ \d+ 1216$", errfile) or b"panicked" in stderr \
            or b"RUST_BACKTRACE" in stderr:
        if pas is not None and b"1217" in pas[1]:
            return "known-pascal-crash"
        return "panic"
    if pas is not None:
        prc, perr = pas
        if b"1217" in perr:
            # Pascal crashed (an unhandled FPC exception, error 217).  The
            # port reports the panic as 1216 or a normal error instead; this
            # is the known correction described in CORRECTIONS.md.
            return "known-pascal-crash"
        if rc == 0 and not errfile.strip() and (prc != 0 or perr.strip()):
            return "EMPTY-ERR-WORST"
        if errfile != perr:
            return "err-differs"
    return "ok"


def one_case(case, args, rnd, files, work):
    """Make and run one case.  Returns (classification, details, casepath)."""
    d = os.path.join(work, "case%03d" % case)
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    kind = args.kind
    sub = args.subkind
    src = None
    env = dict(os.environ, LC_ALL="C", MIZFILES=args.mizfiles)
    # HOME is left alone: the programs must not need it.
    if kind == "a":
        src = rnd.choice(files)
        with open(src, "rb") as fh:
            data = fh.read()
        art = os.path.basename(src)[:-4]
        name = art
        for _ in range(rnd.randint(1, 4)):
            data = damage_article(data, rnd, files, src)
        path = os.path.join(d, art + ".miz")
        with open(path, "wb") as fh:
            fh.write(data)
        prog = args.progdir
        rc1, o1, e1, t1, m1 = run([os.path.join(prog, "makeenv"), art], d,
                                  args.timeout, args.memory)
        if t1 or m1 or (rc1 is not None and rc1 < 0):
            return classify(rc1, read_err(d), e1, t1, m1), \
                "makeenv rc=%s" % rc1, d
        rc, out, err, timed, mem = run([os.path.join(prog, "verifier"), art],
                                      d, args.timeout, args.memory)
        errfile = read_err(d)
        pas = None
        if args.pascal and os.path.isdir(args.pascal):
            pd = os.path.join(d, "pascal")
            os.makedirs(pd)
            shutil.copy(path, os.path.join(pd, art + ".miz"))
            prc1, po1, pe1, pt1, pm1 = run(
                [os.path.join(args.pascal, "makeenv"), art], pd,
                args.timeout, args.memory)
            prc, perr = (prc1, b""), None
            if not (pt1 or pm1 or (prc1 is not None and prc1 < 0)):
                prc2, po2, pe2, pt2, pm2 = run(
                    [os.path.join(args.pascal, "verifier"), art], pd,
                    args.timeout, args.memory)
                perrfile = read_err(pd)
                pas = (prc2, perrfile)
                if pt2:
                    pas = (None, perrfile)  # Pascal does not end either
            else:
                pas = (prc1, b"")
        cls = classify(rc, errfile, err, timed, mem, pas)
        # tests/pascal_errors: articles on which Pascal is known to be wrong
        # and Rust corrects it (PASCAL_ERRORS.md).  Pascal accepts them.
        if cls == "err-differs" and pas and os.sep + "pascal_errors" + os.sep in src \
                and ((pas[0] == 0 and not pas[1].strip())
                     or errfile.startswith(pas[1])):
            cls = "known-correction"
        detail = "verifier rc=%s err=%dB" % (rc, len(errfile))
        if pas is not None:
            detail += " pascal rc=%s err=%dB" % (pas[0], len(pas[1]))
        return cls, detail, d
    if kind == "b":
        # makeenv on a small article, then damage what it made
        src = rnd.choice(files)
        with open(src, "rb") as fh:
            data = fh.read()
        art = os.path.basename(src)[:-4]
        with open(os.path.join(d, art + ".miz"), "wb") as fh:
            fh.write(data)
        prog = args.progdir
        rc1, o1, e1, t1, m1 = run([os.path.join(prog, "makeenv"), art], d,
                                  args.timeout, args.memory)
        made = [f for f in os.listdir(d) if f != art + ".miz"]
        if not made:
            return "ok", "makeenv made nothing (rc=%s)" % rc1, d
        target = os.path.join(d, rnd.choice(made))
        with open(target, "rb") as fh:
            data = fh.read()
        with open(target, "wb") as fh:
            fh.write(damage_bytes(data, rnd, os.path.basename(target)))
        rc, out, err, timed, mem = run([os.path.join(prog, "verifier"), art],
                                      d, args.timeout, args.memory)
        errfile = read_err(d)
        with open(os.path.join(d, "fuzz.stderr"), "wb") as fh:
            fh.write(err)
        return classify(rc, errfile, err, timed, mem), \
            "verifier rc=%s err=%dB" % (rc, len(errfile)), d
    # kind c: vocabulary (.voc) and .frm files
    prog = args.progdir
    mini = os.path.join(ROOT, "tests", "minimml", "mml", "boole.miz")
    if not os.path.exists(mini):
        return "ok", "no article", d
    art = "boole"
    if rnd.random() < 0.5:
        # a vocabulary: a small MIZFILES with one damaged .voc
        mf = os.path.join(d, "mf")
        os.makedirs(os.path.join(mf, "prel", "f"))
        for f in ("mml.ini", "mml.vct"):
            p = os.path.join(args.mizfiles, f)
            if os.path.exists(p):
                shutil.copy(p, os.path.join(mf, f))
        src = None
        for dirpath, dirnames, filenames in os.walk(
                os.path.join(args.mizfiles, "prel")):
            dirnames.sort()
            for f in sorted(filenames):
                if f.endswith(".voc"):
                    src = os.path.join(dirpath, f)
                    break
            if src:
                break
        if not src:
            return "ok", "no .voc", d
        with open(src, "rb") as fh:
            data = fh.read()
        name = "fuzzvoc"
        with open(os.path.join(mf, "prel", "f", name + ".voc"), "wb") as fh:
            fh.write(damage_bytes(data, rnd))
        env2 = dict(env, MIZFILES=mf)
        rc, out, err, timed, mem = run([os.path.join(prog, "checkvoc"), name],
                                      d, args.timeout, args.memory, env=env2)
        return classify(rc, err + read_err(d), err, timed, mem), \
            "checkvoc rc=%s" % rc, d
    # a .frm: makeenv the article, damage its .frm, then verifier
    shutil.copy(mini, os.path.join(d, art + ".miz"))
    rc1, o1, e1, t1, m1 = run([os.path.join(prog, "makeenv"), art], d,
                              args.timeout, args.memory)
    frm = os.path.join(d, art + ".frm")
    if not os.path.exists(frm):
        return "ok", "no .frm (makeenv rc=%s)" % rc1, d
    with open(frm, "rb") as fh:
        data = fh.read()
    with open(frm, "wb") as fh:
        fh.write(damage_bytes(data, rnd))
    rc, out, err, timed, mem = run([os.path.join(prog, "verifier"), art], d,
                                  args.timeout, args.memory)
    with open(os.path.join(d, "fuzz.stderr"), "wb") as fh:
        fh.write(err)
    return classify(rc, read_err(d), err, timed, mem), \
        "verifier rc=%s" % rc, d


def reduce_case(d, args, rnd, files, cls):
    """Cut the damaged input down while the classification stays."""
    inputs = []
    for f in sorted(os.listdir(d)):
        if f.endswith((".miz", ".voc", ".frm", ".dct", ".ini", ".lar", ".pre",
                       ".wsx", ".frx", ".idx", ".err", ".xml", ".syn")) \
                and not f.endswith(".err"):
            inputs.append(os.path.join(d, f))
    if not inputs:
        return
    target = max(inputs, key=os.path.getsize)
    with open(target, "rb") as fh:
        data = fh.read()
    # Try to shorten by removing line ranges; keep the first result that keeps
    # the classification.  At most 12 runs.
    lines = data.split(b"\n")
    runs = 0
    if len(lines) > 8:
        chunk = max(1, len(lines) // 4)
        for _ in range(12):
            if len(lines) <= 8 or runs >= 12:
                break
            a = rnd.randrange(len(lines))
            b = min(len(lines), a + chunk)
            trial = b"\n".join(lines[:a] + lines[b:])
            with open(target, "wb") as fh:
                fh.write(trial)
            c2 = rerun(d, args)
            runs += 1
            if c2 == cls:
                lines = lines[:a] + lines[b:]
            else:
                with open(target, "wb") as fh:
                    fh.write(data if runs == 1 else b"\n".join(lines))
    with open(target, "wb") as fh:
        fh.write(b"\n".join(lines))


def rerun(d, args):
    """Run the programs in an existing case directory again, for reduction."""
    miz = [f for f in os.listdir(d) if f.endswith(".miz")]
    if not miz:
        return None
    art = miz[0][:-4]
    env = dict(os.environ, LC_ALL="C", MIZFILES=args.mizfiles)
    prog = args.progdir
    rc1, o1, e1, t1, m1 = run([os.path.join(prog, "makeenv"), art], d,
                              args.timeout, args.memory)
    if t1 or m1 or (rc1 is not None and rc1 < 0):
        return classify(rc1, read_err(d), e1, t1, m1)
    rc, out, err, timed, mem = run([os.path.join(prog, "verifier"), art], d,
                                  args.timeout, args.memory)
    return classify(rc, read_err(d), err, timed, mem)


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("seed", type=int)
    ap.add_argument("cases", type=int)
    ap.add_argument("progdir")
    ap.add_argument("kind", choices=["a", "b", "c"])
    ap.add_argument("subkind", nargs="?", default=None)
    ap.add_argument("--pascal", default="/pascal")
    ap.add_argument("--mizfiles", default=os.environ.get("MIZFILES", ""))
    ap.add_argument("--timeout", type=float, default=20)
    ap.add_argument("--memory", type=int, default=1024, help="MB per run")
    ap.add_argument("--keep", default=None)
    ap.add_argument("--reduce", action="store_true")
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args(argv)
    args.progdir = os.path.abspath(args.progdir)
    if not args.mizfiles:
        print("fuzz: no MIZFILES (set it or use --mizfiles)", file=sys.stderr)
        return 2
    rnd = random.Random(args.seed)
    files = sources(args.mizfiles)
    if not files:
        print("fuzz: no articles found", file=sys.stderr)
        return 2
    work = tempfile.mkdtemp(prefix="fuzz-%d-" % args.seed)
    counts = {}
    kept = []
    try:
        for n in range(args.cases):
            cls, detail, d = one_case(n, args, rnd, files, work)
            counts[cls] = counts.get(cls, 0) + 1
            if args.list or cls != "ok":
                print("%3d %-16s %s" % (n, cls, detail), flush=True)
            if cls != "ok":
                kept.append((n, cls, d))
            else:
                shutil.rmtree(d, ignore_errors=True)
        if args.keep and kept:
            os.makedirs(args.keep, exist_ok=True)
            for n, cls, d in kept:
                if args.reduce:
                    reduce_case(d, args, rnd, files, cls)
                out = os.path.join(args.keep, "case%03d-%s" % (n, cls))
                shutil.rmtree(out, ignore_errors=True)
                shutil.copytree(d, out)
        print("seed %d kind %s: %s" % (
            args.seed, args.kind,
            " ".join("%s=%d" % kv for kv in sorted(counts.items()))))
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
